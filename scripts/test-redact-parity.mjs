#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const redactSrc = fs.readFileSync(path.join(root, "src/redact.rs"), "utf8");
const redactMatch = redactSrc.match(/pub const JS_REDACT_TEXT_FN: &str = r##"([\s\S]*?)"##;/);
if (!redactMatch) {
  throw new Error("Could not extract JS_REDACT_TEXT_FN from src/redact.rs");
}

const ctx = vm.createContext({});
vm.runInContext(redactMatch[1], ctx);

const fixtures = JSON.parse(
  fs.readFileSync(path.join(root, "tests/redact_parity_cases.json"), "utf8")
);

for (const { input, expected } of fixtures.cases) {
  const once = ctx.sekansRedactText(input);
  if (once !== expected) {
    throw new Error(`JS parity mismatch:\n  input:    ${JSON.stringify(input)}\n  got:      ${JSON.stringify(once)}\n  expected: ${JSON.stringify(expected)}`);
  }
  const twice = ctx.sekansRedactText(once);
  if (twice !== once) {
    throw new Error(`JS redaction not idempotent:\n  input: ${JSON.stringify(input)}\n  once:  ${JSON.stringify(once)}\n  twice: ${JSON.stringify(twice)}`);
  }
}

for (const { input, expected } of fixtures.truncated_cases) {
  const once = ctx.sekansRedactTruncated(input, true);
  if (once !== expected) {
    throw new Error(`JS truncated parity mismatch:\n  input:    ${JSON.stringify(input)}\n  got:      ${JSON.stringify(once)}\n  expected: ${JSON.stringify(expected)}`);
  }
  const twice = ctx.sekansRedactTruncated(once, true);
  if (twice !== once) {
    throw new Error(`JS truncated redaction not idempotent:\n  input: ${JSON.stringify(input)}\n  once:  ${JSON.stringify(once)}\n  twice: ${JSON.stringify(twice)}`);
  }
}

// Verify nested escaped JSON redaction yields valid nested JSON with secret stripped
const nestedPayload = JSON.stringify({
  data: JSON.stringify({
    credentials: ["x\\", "]", "PRIVATE"],
  }),
});
const redactedNested = ctx.sekansRedactText("Error: " + nestedPayload);
if (redactedNested.includes("PRIVATE")) {
  throw new Error(`Nested escaped JSON leaked secret: ${redactedNested}`);
}
const parsedOuter = JSON.parse(redactedNested.slice("Error: ".length));
const parsedInner = JSON.parse(parsedOuter.data);
if (parsedInner.credentials !== "[REDACTED]") {
  throw new Error(`Unexpected nested JSON result: ${JSON.stringify(parsedInner)}`);
}

// Verify >256-char quoted property key redaction and deep nested JSON fail-closed behavior
const longKeyPayload = `Error: {"${"x".repeat(260)}password":"PRIVATE"}`;
if (ctx.sekansRedactText(longKeyPayload).includes("PRIVATE")) {
  throw new Error("Long >256-char quoted property key leaked secret");
}
let deepNested = "https://u:PRIVATE@h";
for (let d = 0; d < 8; d++) deepNested = JSON.stringify([deepNested]);
const deepOut = ctx.sekansRedactText("Error: " + deepNested);
if (deepOut.includes("PRIVATE") || ctx.sekansRedactText(deepOut) !== deepOut) {
  throw new Error("Deep nested JSON failed fail-closed or idempotence check: " + deepOut);
}

// Guard against quadratic regex/URL/JSON/scanner behavior on adversarial inputs
const t0 = performance.now();
const longPlain = "A".repeat(8192);
if (ctx.sekansRedactText(longPlain) !== longPlain) {
  throw new Error("Unexpected mutation of plain 8KB string");
}
const longAlt = "a1".repeat(16384); // 32 KiB alternating letters & digits
if (ctx.sekansRedactText(longAlt) !== longAlt) {
  throw new Error("Unexpected mutation of 32KB alternating string");
}
const longSchemeNoCred = "a1".repeat(8192) + "://127.0.0.1";
if (ctx.sekansRedactText(longSchemeNoCred) !== longSchemeNoCred) {
  throw new Error("Unexpected mutation of 16KB benign scheme string");
}
const longSlashComma = "/,".repeat(4096); // 8 KiB repeated `/,`
if (ctx.sekansRedactText(longSlashComma) !== longSlashComma) {
  throw new Error("Unexpected mutation of 8KB repeated /," );
}
const longAuthCommas = "https://" + ",".repeat(16384);
if (ctx.sekansRedactText(longAuthCommas) !== longAuthCommas) {
  throw new Error("Unexpected mutation of 16KB authority commas");
}
const longAposAuth = "'https://" + "a'".repeat(4096) + "host/path'";
ctx.sekansRedactText(longAposAuth);
const longTruncPlain = "A".repeat(32768);
if (ctx.sekansRedactTruncated(longTruncPlain, true) !== longTruncPlain) {
  throw new Error("Unexpected mutation of 32KB truncated plain string");
}
const longEscBs = 'Error: {"data":"{\\"credentials\\":\\"' + "\\\\".repeat(8192) + 'PRIVATE\\"}"}';
if (ctx.sekansRedactText(longEscBs).includes("PRIVATE")) {
  throw new Error("16KB escaped-backslash credential leaked");
}
const longUnclosedJson = '{"a":'.repeat(4096);
ctx.sekansRedactText(longUnclosedJson);
const longEscQuotes = '"' + '\\"'.repeat(4096);
ctx.sekansRedactText(longEscQuotes);
const collidingKeysObj = "{" + Array.from({ length: 2048 }, (_, idx) => `"//a?x=${idx}":${idx}`).join(",") + "}";
const collidingOut = ctx.sekansRedactText(collidingKeysObj);
if (!collidingOut.includes('"//a [2048]":2047')) {
  throw new Error("2048 colliding keys did not disambiguate cleanly");
}
const repeatedEscAssign = "\\'=a".repeat(8192);
if (ctx.sekansRedactText(repeatedEscAssign) !== repeatedEscAssign) {
  throw new Error("Unexpected mutation of repeated escaped single-quote assignment");
}
const repeatedEscDqAssign = '\\\\\\"=a'.repeat(8192);
if (ctx.sekansRedactText(repeatedEscDqAssign) !== repeatedEscDqAssign) {
  throw new Error("Unexpected mutation of repeated escaped double-quote assignment");
}
const repeatedClosingBraces = "https://u:" + "}".repeat(32740) + "a";
if (ctx.sekansRedactTruncated(repeatedClosingBraces, true) !== "https://[REDACTED]") {
  throw new Error("Failed linear truncated-authority check on repeated closing braces");
}
// Verify O(n) growth ratio on repeated spaces inside URL userinfo (P1-3)
const spT1 = performance.now();
const spSmall = "https://" + "a".repeat(2048) + ":p" + " ".repeat(2048) + "@host/path";
if (ctx.sekansRedactText(spSmall) !== "https://[REDACTED]@host/path") {
  throw new Error("Failed space-in-userinfo redaction (n=2048)");
}
const spMsSmall = performance.now() - spT1;
const spT2 = performance.now();
const spBig = "https://" + "a".repeat(16384) + ":p" + " ".repeat(16384) + "@host/path";
if (ctx.sekansRedactText(spBig) !== "https://[REDACTED]@host/path") {
  throw new Error("Failed space-in-userinfo redaction (n=16384)");
}
const spMsBig = performance.now() - spT2;
if (spMsBig > 500) {
  throw new Error(`Space-in-userinfo redaction is superlinear: n=2048=${spMsSmall.toFixed(1)}ms, n=16384=${spMsBig.toFixed(1)}ms`);
}
// Verify unified sekansSanitizeUrl strips extra-slash & single-slash special URL credentials (P0-3)
for (const [rawUrl, wantUrl] of [
  ["https:///bob:PRIVATE@host/path?code=q", "https://host/path"],
  ["///bob:PRIVATE@host/path?code=q", "//host/path"],
  ["http:/bob:PRIVATE@host/path#frag", "http://host/path"],
  ["//bob:PRIVATE@host/path?a=1", "//host/path"],
  ["/checkout?secret=1", "/checkout"],
]) {
  const got = ctx.sekansSanitizeUrl(rawUrl);
  if (got !== wantUrl) {
    throw new Error(`sekansSanitizeUrl mismatch for ${rawUrl}: got ${got}, want ${wantUrl}`);
  }
}
const elapsedMs = performance.now() - t0;
if (elapsedMs > 2500) {
  throw new Error(`Redaction too slow on adversarial stress inputs: ${elapsedMs.toFixed(1)}ms (expected < 2500ms)`);
}

console.log(
  `Redaction JS parity passed (${fixtures.cases.length} cases + ${fixtures.truncated_cases.length} truncated cases, all idempotent; linear stress suite in ${elapsedMs.toFixed(2)}ms).`
);

// Also verify the proxied bridge's sanitizeConsoleValue + redactAndCap + console.error pipeline
const proxySrc = fs.readFileSync(path.join(root, "src/proxy.rs"), "utf8");
const bridgeTplMatch = proxySrc.match(/pub fn bridge_js[\s\S]*?format!\(\s*r##"([\s\S]*?)"##\s*\)/);
if (!bridgeTplMatch) {
  throw new Error("Could not extract bridge_js template from src/proxy.rs");
}
const bridgeJs = bridgeTplMatch[1]
  .replace(/\{\{/g, "{")
  .replace(/\}\}/g, "}")
  .replace(/\{studio_port\}/g, "4173")
  .replace(/\{capture_body_js\}/g, "false")
  .replace(/\{redact_js\}/g, redactMatch[1]);
new vm.Script(bridgeJs);

// Execute the ACTUAL console.error override & network excerpt helpers extracted from reconstructed bridge_js
const sanitizeUrlMatch = bridgeJs.match(/function sanitizeUrl\(raw\) \{[\s\S]*?\n  \}/);
const redactAndCapMatch = bridgeJs.match(/function redactAndCap\(raw, maxLen(?:, extraTruncated)?\) \{[\s\S]*?\n  \}/);
const sanitizeConsoleMatch = bridgeJs.match(/function sanitizeConsoleValue\(val, depth = 0, seen = new WeakSet\(\)\) \{[\s\S]*?\n  \}/);
const consoleOverrideMatch = bridgeJs.match(/const origError = console\.error\.bind\(console\);[\s\S]*?return origError\(\.\.\.args\);\n  \};/);
const reportNetworkMatch = bridgeJs.match(/function reportNetwork\(entry\) \{[\s\S]*?\n  \}/);
const readBoundedBodyMatch = bridgeJs.match(/async function readBoundedErrorBody\(cloned\) \{[\s\S]*?\n  \}/);
if (!sanitizeUrlMatch || !redactAndCapMatch || !sanitizeConsoleMatch || !consoleOverrideMatch || !reportNetworkMatch || !readBoundedBodyMatch) {
  throw new Error("Could not extract actual bridge console.error / network helpers from reconstructed bridge_js");
}

const postedEvents = [];
let origCalls = 0;
const mockConsole = { error: () => { origCalls++; } };
const bridgeCtx = vm.createContext({
  JSON, Object, Array, WeakSet, Error, String, Number, Boolean, RegExp, Math, URL, TextDecoder, TextEncoder, Uint8Array,
  CAPTURE_RESPONSE_BODY: true,
  recentFailedRequests: [],
  console: mockConsole,
  location: { pathname: "/checkout?secret=1" },
  post: (payload) => { postedEvents.push(payload); },
});
vm.runInContext(
  `${redactMatch[1]}\n${sanitizeUrlMatch[0]}\n${redactAndCapMatch[0]}\n${sanitizeConsoleMatch[0]}\n${consoleOverrideMatch[0]}\n${reportNetworkMatch[0]}\n${readBoundedBodyMatch[0]}`,
  bridgeCtx
);

function invokeActualConsoleError(...args) {
  const before = postedEvents.length;
  mockConsole.error(...args);
  if (postedEvents.length !== before + 1) {
    throw new Error("Actual bridge console.error override did not emit a sekans:error event");
  }
  return postedEvents[postedEvents.length - 1];
}

const bigEscPwd = JSON.stringify({ msg: 'password="PRIVATE"', trail: "a".repeat(33000) });
const ev1 = invokeActualConsoleError(bigEscPwd);
if (ev1.type !== "sekans:error" || ev1.kind !== "console" || ev1.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked truncated escaped password: ${JSON.stringify(ev1)}`);
}

const bigEscTabPwd = JSON.stringify({ msg: 'password=\t"PRIVATE"', trail: "a".repeat(33000) });
const ev2 = invokeActualConsoleError(bigEscTabPwd);
if (ev2.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked truncated tab-escaped password: ${JSON.stringify(ev2)}`);
}

const protoPayload = JSON.parse('{"__proto__":"first","other":"kept"}');
const ev3 = invokeActualConsoleError(protoPayload);
if (ev3.message !== '{"__proto__":"first","other":"kept"}') {
  throw new Error(`Actual bridge console.error dropped __proto__ property: ${JSON.stringify(ev3)}`);
}

const ev4 = invokeActualConsoleError({ "https://h/p?code=PRIVATE": "first", "https://h/p": "second" });
if (ev4.message !== '{"https://h/p":"first","https://h/p [2]":"second"}') {
  throw new Error(`Actual bridge console.error lost colliding URL property: ${JSON.stringify(ev4)}`);
}

const ev5 = invokeActualConsoleError({
  "api key": "PRIVATE",
  "private key": "PRIVATE",
  "api.key": "PRIVATE",
  "access token": "PRIVATE",
  "https://bob:PRIVATE@host/path?code=PRIVATE": "failed",
});
if (ev5.message.includes("PRIVATE") || ev5.source !== "/checkout") {
  throw new Error(`Actual bridge console.error leaked compound/URL key secret: ${JSON.stringify(ev5)}`);
}

const ev6 = invokeActualConsoleError(
  JSON.stringify({ password: "x", msg: 'user["password"]=PRIVATE', trail: "a".repeat(33000) })
);
if (ev6.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked truncated JSON after sensitive field: ${JSON.stringify(ev6)}`);
}

const ev7 = invokeActualConsoleError("password=%s", "PRIVATE");
if (ev7.message !== "password=[REDACTED]") {
  throw new Error(`Actual bridge console.error failed printf password=%s: ${JSON.stringify(ev7)}`);
}

const ev8 = invokeActualConsoleError("apiKey=%s", "my secret key");
if (ev8.message.includes("secret") || (ev8.message !== "apiKey=[REDACTED]" && ev8.message !== 'apiKey="[REDACTED]"')) {
  throw new Error(`Actual bridge console.error failed printf multi-word apiKey=%s: ${JSON.stringify(ev8)}`);
}

const ev9 = invokeActualConsoleError("password: %o", { a: "PRIVATE" });
if (ev9.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked printf object password: %o: ${JSON.stringify(ev9)}`);
}

const ev10 = invokeActualConsoleError("password:", "multi word PRIVATE");
if (ev10.message.includes("PRIVATE") || (ev10.message !== "password: [REDACTED]" && ev10.message !== 'password: "[REDACTED]"')) {
  throw new Error(`Actual bridge console.error failed multi-arg password:: ${JSON.stringify(ev10)}`);
}

const ev11 = invokeActualConsoleError("https://bob:\u00a0PRIVATE" + "a".repeat(33000) + "@host/path");
if (ev11.message !== "https://[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked truncated nbsp authority: ${JSON.stringify(ev11)}`);
}

const ev12 = invokeActualConsoleError('password="%s"', 'a"PRIVATE');
if (ev12.message !== 'password="[REDACTED]"') {
  throw new Error(`Actual bridge console.error leaked quoted printf password: ${JSON.stringify(ev12)}`);
}

const ev13 = invokeActualConsoleError("password=%s user=%s ".padEnd(32769, "x"), "PRIVATE", "bob");
if (ev13.message.includes("PRIVATE") || !ev13.message.startsWith("password=[REDACTED] user=bob ")) {
  throw new Error(`Actual bridge console.error shifted oversized format args: ${JSON.stringify(ev13)}`);
}

const ev14 = invokeActualConsoleError("password=%s%s", "prefix", "PRIVATE");
if (ev14.message !== "password=[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked adjacent printf suffix: ${JSON.stringify(ev14)}`);
}

const ev15 = invokeActualConsoleError("password=%s-%s user=%s", "prefix", "PRIVATE", "bob");
if (ev15.message !== "password=[REDACTED] user=bob") {
  throw new Error(`Actual bridge console.error leaked hyphenated printf suffix: ${JSON.stringify(ev15)}`);
}

const ev16 = invokeActualConsoleError("A".repeat(399) + "😊");
if (ev16.message !== "A".repeat(399) || /[\uD800-\uDFFF]/.test(ev16.message)) {
  throw new Error(`Actual bridge console.error emitted dangling surrogate at 400-char boundary: ${JSON.stringify(ev16)}`);
}

const ev17 = invokeActualConsoleError("İ".repeat(13) + " https:\\u002f\\u002fbob:PRIVATE" + "a".repeat(33000));
if (ev17.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked Unicode-expanded truncated authority: ${JSON.stringify(ev17)}`);
}

const fmtT0 = performance.now();
const ev18 = invokeActualConsoleError("%s".repeat(8192), ...Array(8192).fill(" "));
const fmtElapsedMs = performance.now() - fmtT0;
if (fmtElapsedMs > 500) {
  throw new Error(`Actual bridge console.error formatting is superlinear on 8192 whitespace args: ${fmtElapsedMs.toFixed(1)}ms`);
}

const ev19 = invokeActualConsoleError("password=%s" + "x".repeat(32768) + " password=%s", "ok", "PRIVATE");
if (ev19.message.includes("PRIVATE") || ev19.message !== "password=[REDACTED]") {
  throw new Error(`Actual bridge console.error exposed omitted placeholder arg after truncated format string: ${JSON.stringify(ev19)}`);
}

const ev20 = invokeActualConsoleError('password="%s\\" %s" user=%s', "a", "PRIVATE", "ben");
if (ev20.message.includes("PRIVATE") || ev20.message !== 'password="[REDACTED]" user=ben') {
  throw new Error(`Actual bridge console.error escaped quote terminated sensitive printf context: ${JSON.stringify(ev20)}`);
}

const ev21 = invokeActualConsoleError('password="prefix%s"', 'a"PRIVATE');
if (ev21.message.includes("PRIVATE") || ev21.message !== 'password="[REDACTED]"') {
  throw new Error(`Actual bridge console.error literal prefix broke sensitive printf redaction: ${JSON.stringify(ev21)}`);
}

const ev22 = invokeActualConsoleError("https://bob:PRIVATE}" + "a".repeat(32768) + "@host/path");
if (ev22.message.includes("PRIVATE") || ev22.message !== "https://[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked truncated closing-brace authority: ${JSON.stringify(ev22)}`);
}

const ev23 = invokeActualConsoleError('password=\\"%s\\"', "PRIVATE");
if (ev23.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked escaped opening-quote printf password: ${JSON.stringify(ev23)}`);
}

const ev24 = invokeActualConsoleError(JSON.stringify({ msg: 'password="%s"' }), "PRIVATE");
if (ev24.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked JSON-nested printf password: ${JSON.stringify(ev24)}`);
}

const ev25 = invokeActualConsoleError("Authorization=Bearer %s", "PRIVATE");
if (ev25.message.includes("PRIVATE") || ev25.message !== "Authorization=[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked Authorization=Bearer: ${JSON.stringify(ev25)}`);
}

const ev26 = invokeActualConsoleError("authorization=Basic %s", "PRIVATE");
if (ev26.message.includes("PRIVATE") || ev26.message !== "authorization=[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked authorization=Basic: ${JSON.stringify(ev26)}`);
}

const ev27 = invokeActualConsoleError('user["p\\u{61}ssword"]=%s', "PRIVATE");
if (ev27.message.includes("PRIVATE") || ev27.message !== 'user["p\\u{61}ssword"]=[REDACTED]') {
  throw new Error(`Actual bridge console.error leaked braced Unicode bracket key: ${JSON.stringify(ev27)}`);
}

const ev28 = invokeActualConsoleError(JSON.stringify({ msg: 'password=\t"%s"' }), "PRIVATE");
if (ev28.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked tab-escaped printf password: ${JSON.stringify(ev28)}`);
}

const ev29 = invokeActualConsoleError(JSON.stringify({ msg: JSON.stringify({ msg: 'password="%s"' }) }), "PRIVATE");
if (ev29.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked double-nested JSON printf password: ${JSON.stringify(ev29)}`);
}

const ev30 = invokeActualConsoleError('"Authorization": Bearer %s', "PRIVATE");
if (ev30.message.includes("PRIVATE") || ev30.message !== '"Authorization": [REDACTED]') {
  throw new Error(`Actual bridge console.error leaked quoted Authorization header: ${JSON.stringify(ev30)}`);
}

const ev31 = invokeActualConsoleError('headers["Authorization"] = Bearer %s', "PRIVATE");
if (ev31.message.includes("PRIVATE") || ev31.message !== 'headers["Authorization"] = [REDACTED]') {
  throw new Error(`Actual bridge console.error leaked bracketed Authorization header: ${JSON.stringify(ev31)}`);
}

const ev32 = invokeActualConsoleError("authHeader=Bearer %s", "PRIVATE");
if (ev32.message.includes("PRIVATE") || ev32.message !== "authHeader=[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked authHeader: ${JSON.stringify(ev32)}`);
}

const ev33 = invokeActualConsoleError('headers["Cookie"]=sid=ok; session=%s', "PRIVATE");
if (ev33.message.includes("PRIVATE") || ev33.message !== 'headers["Cookie"]=[REDACTED]') {
  throw new Error(`Actual bridge console.error leaked bracketed Cookie header: ${JSON.stringify(ev33)}`);
}

const ev34 = invokeActualConsoleError('user["p\\u{0000061}ssword"]=%s', "PRIVATE");
if (ev34.message.includes("PRIVATE") || ev34.message !== 'user["p\\u{0000061}ssword"]=[REDACTED]') {
  throw new Error(`Actual bridge console.error leaked zero-padded braced Unicode key: ${JSON.stringify(ev34)}`);
}

const ev35 = invokeActualConsoleError("password=%s", ";PRIVATE");
if (ev35.message.includes("PRIVATE") || ev35.message !== "password=[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked semicolon password arg: ${JSON.stringify(ev35)}`);
}

const ev36 = invokeActualConsoleError("password=%s", "abc,PRIVATE");
if (ev36.message.includes("PRIVATE") || ev36.message !== "password=[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked comma password arg: ${JSON.stringify(ev36)}`);
}

const ev37 = invokeActualConsoleError("password=%s%s", "one two", "PRIVATE");
if (ev37.message.includes("PRIVATE") || ev37.message !== "password=[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked adjacent multi-word password args: ${JSON.stringify(ev37)}`);
}

const ev38 = invokeActualConsoleError(JSON.stringify({ msg: 'password=\t"%s"' }), 'abc"PRIVATE');
if (ev38.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked nested JSON quote-breaking password: ${JSON.stringify(ev38)}`);
}

const ev39 = invokeActualConsoleError(JSON.stringify({ msg: JSON.stringify({ msg: 'password="%s"' }) }), 'abc"PRIVATE');
if (ev39.message.includes("PRIVATE")) {
  throw new Error(`Actual bridge console.error leaked double-nested JSON quote-breaking password: ${JSON.stringify(ev39)}`);
}

const ev40 = invokeActualConsoleError("https://bob:PRIVATE foo" + "a".repeat(33000) + "@host/path");
if (ev40.message.includes("PRIVATE") || ev40.message !== "https://[REDACTED]") {
  throw new Error(`Actual bridge console.error leaked truncated space-in-userinfo authority: ${JSON.stringify(ev40)}`);
}

if (origCalls !== 40) {
  throw new Error(`Expected 40 forwarded calls to origError, got ${origCalls}`);
}

// Verify network excerpt surrogate-pair slicing (P2-1) & pre-normalization URL redaction (P1-1)
const encoder = new TextEncoder();
const emojiBodyBytes = encoder.encode("A".repeat(359) + "😀");
let bodyReadDone = false;
const fakeResponse = {
  body: {
    getReader: () => ({
      read: async () => {
        if (bodyReadDone) return { done: true, value: undefined };
        bodyReadDone = true;
        return { done: false, value: emojiBodyBytes };
      },
      cancel: async () => {},
    }),
  },
};
const boundedExcerpt = await bridgeCtx.readBoundedErrorBody(fakeResponse);
if (boundedExcerpt !== "A".repeat(359) || /[\uD800-\uDFFF]/.test(boundedExcerpt)) {
  throw new Error(`readBoundedErrorBody split surrogate pair at 360 boundary: ${JSON.stringify(boundedExcerpt)}`);
}
const nbspUrlBytes = encoder.encode("https://bob:PRIVATE\u00a0ab@host/path");
let nbspDone = false;
const nbspExcerpt = await bridgeCtx.readBoundedErrorBody({
  body: {
    getReader: () => ({
      read: async () => {
        if (nbspDone) return { done: true, value: undefined };
        nbspDone = true;
        return { done: false, value: nbspUrlBytes };
      },
      cancel: async () => {},
    }),
  },
});
if (nbspExcerpt.includes("PRIVATE") || nbspExcerpt !== "https://[REDACTED]@host/path") {
  throw new Error(`readBoundedErrorBody normalized NBSP before URL redaction: ${JSON.stringify(nbspExcerpt)}`);
}
const netBefore = postedEvents.length;
bridgeCtx.reportNetwork({
  kind: "fetch",
  method: "POST",
  url: "/api/test",
  status: 500,
  ok: false,
  error_body: "A".repeat(119) + "😀",
});
const netErrEv = postedEvents[postedEvents.length - 1];
if (postedEvents.length !== netBefore + 2 || netErrEv.type !== "sekans:error" || /[\uD800-\uDFFF]/.test(netErrEv.message)) {
  throw new Error(`reportNetwork split surrogate pair at 120 boundary: ${JSON.stringify(netErrEv)}`);
}

console.log(`Actual bridge console.error & network regression suite passed (40/40 console + 3/3 network; 8192-arg stress in ${fmtElapsedMs.toFixed(2)}ms; space-in-userinfo n=16384 in ${spMsBig.toFixed(2)}ms).`);
