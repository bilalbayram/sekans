#!/usr/bin/env node
/**
 * Live side-by-side differential test suite comparing the Rust `sekans` reference
 * binary against the Blood `blood/sekans` binary across CLI, init, HTTP Studio,
 * Host/Origin guards, Review/Pin CRUD + bidirectional state.json interchange,
 * Streamable HTTP MCP (all 10 tools), live SSE, and live HTTP/gzip/SSE/WS reverse proxy.
 */
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync, existsSync } from "node:fs";
import http from "node:http";
import net from "node:net";
import { tmpdir } from "node:os";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { createHash } from "node:crypto";

const __dirname = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(__dirname, "..");

const bloodBin = resolve(repoRoot, "blood/sekans");
const rustBin = existsSync(resolve(repoRoot, "target/release/sekans"))
  ? resolve(repoRoot, "target/release/sekans")
  : resolve(repoRoot, "target/debug/sekans");

assert.ok(existsSync(bloodBin), `Blood binary missing at ${bloodBin}`);
assert.ok(existsSync(rustBin), `Rust binary missing at ${rustBin} (run cargo build first)`);

let passed = 0;
function ok(label) {
  passed += 1;
  console.log(`  [PASS] ${label}`);
}

// =========================================================================
// 1. CLI & Init differential tests
// =========================================================================
console.log("\n=== 1. CLI & init differential tests ===");
{
  const rVer = spawnSync(rustBin, ["--version"], { encoding: "utf8" });
  const bVer = spawnSync(bloodBin, ["--version"], { encoding: "utf8" });
  assert.equal(rVer.status, 0);
  assert.equal(bVer.status, 0);
  assert.equal(bVer.stdout.trim(), rVer.stdout.trim());
  ok(`--version exact match (${bVer.stdout.trim()})`);

  const rHelp = spawnSync(rustBin, ["--help"], { encoding: "utf8" });
  const bHelp = spawnSync(bloodBin, ["--help"], { encoding: "utf8" });
  assert.equal(rHelp.status, 0);
  assert.equal(bHelp.status, 0);
  assert.ok(bHelp.stdout.includes("--port") && bHelp.stdout.includes("init"));
  ok("--help exits 0 with flags & init");

  const rBadPort = spawnSync(rustBin, ["--port", "99999"], { encoding: "utf8" });
  const bBadPort = spawnSync(bloodBin, ["--port", "99999"], { encoding: "utf8" });
  assert.equal(rBadPort.status, 2);
  assert.equal(bBadPort.status, 2);
  ok("--port 99999 exits 2 on both Rust and Blood");

  const initDirR = mkdtempSync(join(tmpdir(), "sekans-diff-init-r-"));
  const initDirB = mkdtempSync(join(tmpdir(), "sekans-diff-init-b-"));
  try {
    for (const d of [initDirR, initDirB]) {
      writeFileSync(
        join(d, "package.json"),
        JSON.stringify({ name: "diff-demo", dependencies: { next: "^15.0.0" } })
      );
      mkdirSync(join(d, "src/app/billing"), { recursive: true });
      writeFileSync(join(d, "src/app/page.tsx"), "export default function Home() {}");
      writeFileSync(join(d, "src/app/billing/page.tsx"), "export default function Billing() {}");
    }
    const rInit = spawnSync(rustBin, ["init", "-u", "3123"], { cwd: initDirR, encoding: "utf8" });
    const bInit = spawnSync(bloodBin, ["init", "-u", "3123"], { cwd: initDirB, encoding: "utf8" });
    assert.equal(rInit.status, 0, rInit.stderr);
    assert.equal(bInit.status, 0, bInit.stderr);

    const rToml = readFileSync(join(initDirR, "sekans.toml"), "utf8");
    const bToml = readFileSync(join(initDirB, "sekans.toml"), "utf8");
    assert.ok(rToml.includes('name = "diff-demo"') && bToml.includes('name = "diff-demo"'));
    assert.ok(rToml.includes('path = "/billing"') && bToml.includes('path = "/billing"'));
    assert.ok(rToml.includes("http://127.0.0.1:3123") && bToml.includes("http://127.0.0.1:3123"));

    // Overwrite refused without --force (exit 1), allowed with --force (exit 0)
    assert.equal(spawnSync(rustBin, ["init", "-u", "3123"], { cwd: initDirR }).status, 1);
    assert.equal(spawnSync(bloodBin, ["init", "-u", "3123"], { cwd: initDirB }).status, 1);
    assert.equal(spawnSync(rustBin, ["init", "-u", "3124", "--force"], { cwd: initDirR }).status, 0);
    assert.equal(spawnSync(bloodBin, ["init", "-u", "3124", "--force"], { cwd: initDirB }).status, 0);
    ok("sekans init discovery, TOML generation, and --force overwrite parity");
  } finally {
    rmSync(initDirR, { recursive: true, force: true });
    rmSync(initDirB, { recursive: true, force: true });
  }
}

// =========================================================================
// Helper: mock upstream supporting gzip HTML, delayed SSE, and WS HMR
// =========================================================================
function startMockUpstream() {
  return new Promise((resolveStart) => {
    const server = http.createServer((req, res) => {
      if (req.url === "/sse") {
        res.writeHead(200, {
          "Content-Type": "text/event-stream",
          "Cache-Control": "no-cache",
        });
        res.write("data: first-chunk\n\n");
        setTimeout(() => {
          res.write("data: second-chunk\n\n");
          res.end();
        }, 350);
        return;
      }
      if (req.url === "/redirect") {
        const addr = server.address();
        res.writeHead(302, {
          Location: `http://127.0.0.1:${addr.port}/next-step`,
        });
        res.end();
        return;
      }
      const html = "<!doctype html><html><body><h1>Upstream App</h1></body></html>";
      const gz = gzipSync(Buffer.from(html, "utf8"));
      res.writeHead(200, {
        "Content-Type": "text/html; charset=utf-8",
        "Content-Encoding": "gzip",
        "X-Frame-Options": "DENY",
        "Content-Security-Policy": "default-src 'self'; frame-ancestors 'none'; script-src 'self'",
        "Set-Cookie": ["sid=abc; HttpOnly; Secure", "theme=dark; Secure; Path=/"],
      });
      res.end(gz);
    });

    server.on("upgrade", (req, socket) => {
      const key = req.headers["sec-websocket-key"];
      const proto = req.headers["sec-websocket-protocol"] || "";
      const chosen = proto
        .split(",")
        .map((s) => s.trim())
        .find(Boolean);
      const accept = createHash("sha1")
        .update(key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11")
        .digest("base64");
      let head =
        "HTTP/1.1 101 Switching Protocols\r\n" +
        "Upgrade: websocket\r\n" +
        "Connection: Upgrade\r\n" +
        `Sec-WebSocket-Accept: ${accept}\r\n`;
      if (chosen) head += `Sec-WebSocket-Protocol: ${chosen}\r\n`;
      head += "\r\n";
      socket.write(head);

      socket.on("data", (buf) => {
        // Parse single small masked client text frame and echo unmasked back
        if (buf.length < 6) return;
        const opcode = buf[0] & 0x0f;
        if (opcode === 0x8) {
          socket.end(Buffer.from([0x88, 0x00]));
          return;
        }
        const masked = (buf[1] & 0x80) !== 0;
        const len = buf[1] & 0x7f;
        if (!masked || len >= 126 || buf.length < 6 + len) return;
        const mask = buf.subarray(2, 6);
        const payload = Buffer.alloc(len);
        for (let i = 0; i < len; i++) payload[i] = buf[6 + i] ^ mask[i & 3];
        const reply = Buffer.from("echo:" + payload.toString("utf8"), "utf8");
        const frame = Buffer.concat([Buffer.from([0x81, reply.length]), reply]);
        socket.write(frame);
      });
    });

    server.listen(0, "127.0.0.1", () => {
      resolveStart({ server, port: server.address().port });
    });
  });
}

function startSekans(binPath, configPath, cwd) {
  return new Promise((resolveProc, rejectProc) => {
    const proc = spawn(binPath, ["--config", configPath, "--port", "0"], {
      cwd,
      stdio: ["ignore", "pipe", "pipe"],
    });
    let stdout = "";
    let stderr = "";
    let settled = false;
    const timer = setTimeout(() => {
      if (!settled) {
        settled = true;
        proc.kill("SIGKILL");
        rejectProc(new Error(`Timed out starting ${binPath}\nstdout:\n${stdout}\nstderr:\n${stderr}`));
      }
    }, 10000);

    proc.stdout.on("data", (chunk) => {
      stdout += chunk.toString("utf8");
      const studioMatch = stdout.match(/Studio\s*:\s*http:\/\/127\.0\.0\.1:(\d+)/);
      const proxyMatch = stdout.match(/Proxy\s*:\s*\S+\s*→\s*http:\/\/127\.0\.0\.1:(\d+)/);
      if (!settled && studioMatch && proxyMatch) {
        settled = true;
        clearTimeout(timer);
        resolveProc({
          proc,
          studioPort: Number(studioMatch[1]),
          proxyPort: Number(proxyMatch[1]),
          stop: () =>
            new Promise((r) => {
              proc.once("exit", () => r());
              proc.kill("SIGTERM");
              setTimeout(() => {
                try {
                  proc.kill("SIGKILL");
                } catch {}
                r();
              }, 1000);
            }),
        });
      }
    });
    proc.stderr.on("data", (c) => {
      stderr += c.toString("utf8");
    });
    proc.once("exit", (code) => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        rejectProc(new Error(`${binPath} exited early (${code})\nstdout:\n${stdout}\nstderr:\n${stderr}`));
      }
    });
  });
}

function rawHttpRequest(port, path, { method = "GET", headers = {}, body = null } = {}) {
  return new Promise((res, rej) => {
    const req = http.request({ host: "127.0.0.1", port, path, method, headers }, (resp) => {
      const chunks = [];
      resp.on("data", (c) => chunks.push(c));
      resp.on("end", () => {
        res({
          status: resp.statusCode,
          headers: resp.headers,
          rawHeaders: resp.rawHeaders,
          body: Buffer.concat(chunks).toString("utf8"),
        });
      });
    });
    req.on("error", rej);
    if (body !== null) req.write(body);
    req.end();
  });
}

function testWsHmr(port) {
  return new Promise((res, rej) => {
    const sock = net.connect(port, "127.0.0.1", () => {
      sock.write(
        "GET /hmr HTTP/1.1\r\n" +
          `Host: 127.0.0.1:${port}\r\n` +
          "Upgrade: websocket\r\n" +
          "Connection: Upgrade\r\n" +
          "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n" +
          "Sec-WebSocket-Version: 13\r\n" +
          "Sec-WebSocket-Protocol: vite-hmr\r\n" +
          "\r\n"
      );
    });
    let stage = "head";
    let buf = Buffer.alloc(0);
    let negotiatedProto = "";
    const timer = setTimeout(() => {
      sock.destroy();
      rej(new Error("WS HMR timed out"));
    }, 5000);

    sock.on("data", (chunk) => {
      buf = Buffer.concat([buf, chunk]);
      if (stage === "head") {
        const sep = buf.indexOf("\r\n\r\n");
        if (sep < 0) return;
        const headText = buf.subarray(0, sep).toString("utf8");
        buf = buf.subarray(sep + 4);
        assert.ok(headText.startsWith("HTTP/1.1 101"), `Expected 101, got: ${headText}`);
        const m = headText.match(/sec-websocket-protocol:\s*([^\r\n]+)/i);
        negotiatedProto = m ? m[1].trim() : "";
        stage = "frame";
        // Send masked text frame "ping-hmr"
        const payload = Buffer.from("ping-hmr", "utf8");
        const mask = Buffer.from([1, 2, 3, 4]);
        const masked = Buffer.alloc(payload.length);
        for (let i = 0; i < payload.length; i++) masked[i] = payload[i] ^ mask[i & 3];
        sock.write(Buffer.concat([Buffer.from([0x81, 0x80 | payload.length]), mask, masked]));
      }
      if (stage === "frame" && buf.length >= 2) {
        const len = buf[1] & 0x7f;
        if (buf.length >= 2 + len) {
          const text = buf.subarray(2, 2 + len).toString("utf8");
          clearTimeout(timer);
          sock.destroy();
          res({ negotiatedProto, text });
        }
      }
    });
    sock.on("error", (e) => {
      clearTimeout(timer);
      rej(e);
    });
  });
}

function testDelayedSse(port) {
  return new Promise((res, rej) => {
    const t0 = Date.now();
    let firstChunkMs = null;
    let body = "";
    const req = http.request({ host: "127.0.0.1", port, path: "/sse", method: "GET" }, (resp) => {
      assert.equal(resp.statusCode, 200);
      resp.on("data", (c) => {
        body += c.toString("utf8");
        if (firstChunkMs === null && body.includes("first-chunk")) {
          firstChunkMs = Date.now() - t0;
        }
      });
      resp.on("end", () => {
        const totalMs = Date.now() - t0;
        res({ firstChunkMs, totalMs, body });
      });
    });
    req.on("error", rej);
    req.end();
  });
}

async function runSuiteAgainst(label, inst) {
  const { studioPort, proxyPort } = inst;

  // 1. GET /
  const root = await rawHttpRequest(studioPort, "/");
  assert.equal(root.status, 200);
  assert.ok(root.body.startsWith("<!doctype html>"));
  assert.ok(root.body.includes("function sekansRedactText"));
  assert.equal((root.headers["x-frame-options"] || "").toUpperCase(), "DENY");
  assert.ok((root.headers["content-security-policy"] || "").includes("frame-ancestors 'none'"));
  assert.equal(root.headers["referrer-policy"], "no-referrer");

  // 2. GET /__sekans/bridge.js
  const bridge = await rawHttpRequest(studioPort, "/__sekans/bridge.js", {
    headers: { Origin: `http://127.0.0.1:${proxyPort}` },
  });
  assert.equal(bridge.status, 200);
  assert.ok(bridge.body.includes(`http://127.0.0.1:${studioPort}`));
  assert.ok((bridge.headers["cache-control"] || "").includes("no-store"));

  // 3. Host / Origin security guards
  const badHost = await rawHttpRequest(studioPort, "/api/bootstrap", {
    headers: { Host: `evil.example:${studioPort}` },
  });
  assert.equal(badHost.status, 403);
  const badOrigin = await rawHttpRequest(studioPort, "/api/bootstrap", {
    headers: { Origin: `http://127.0.0.1:${proxyPort}` },
  });
  assert.equal(badOrigin.status, 403);

  // 4. GET /api/bootstrap
  const bootRes = await rawHttpRequest(studioPort, "/api/bootstrap");
  assert.equal(bootRes.status, 200);
  const boot = JSON.parse(bootRes.body);
  assert.equal(boot.project.name, "DiffApp");
  assert.equal(boot.screens.length, 2);
  assert.equal(boot.targets.length, 1);
  assert.equal(boot.targets[0].proxy_url, `http://127.0.0.1:${proxyPort}`);

  // 5. MCP protocol compliance & all 10 tools
  const mcpGet = await rawHttpRequest(studioPort, "/mcp", { method: "GET" });
  assert.equal(mcpGet.status, 405);

  const mcpBadProto = await rawHttpRequest(studioPort, "/mcp", {
    method: "POST",
    headers: { "Content-Type": "application/json", "MCP-Protocol-Version": "1999-01-01" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "ping" }),
  });
  assert.equal(mcpBadProto.status, 400);

  const mcpInit = await rawHttpRequest(studioPort, "/mcp", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "initialize",
      params: { protocolVersion: "2025-11-25", clientInfo: { name: "DiffTester", version: "1.0" } },
    }),
  });
  assert.equal(mcpInit.status, 200);
  const initJson = JSON.parse(mcpInit.body);
  assert.equal(initJson.result.protocolVersion, "2025-11-25");
  assert.equal(initJson.result.serverInfo.name, "sekans");

  const mcpNotify = await rawHttpRequest(studioPort, "/mcp", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }),
  });
  assert.equal(mcpNotify.status, 202);

  const mcpTools = await rawHttpRequest(studioPort, "/mcp", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 2, method: "tools/list" }),
  });
  assert.equal(mcpTools.status, 200);
  const toolNames = JSON.parse(mcpTools.body).result.tools.map((t) => t.name).sort();

  // 6. Live Studio SSE + MCP navigate broadcast
  const sseEvent = await new Promise((res, rej) => {
    const timer = setTimeout(() => rej(new Error(`[${label}] Studio SSE timed out`)), 5000);
    const req = http.request({ host: "127.0.0.1", port: studioPort, path: "/api/events" }, (resp) => {
      assert.equal(resp.statusCode, 200);
      let buf = "";
      resp.on("data", (c) => {
        buf += c.toString("utf8");
        for (const line of buf.split("\n")) {
          const m = line.match(/^data:\s*(\{.*\})\r?$/);
          if (m) {
            const parsed = JSON.parse(m[1]);
            if (parsed.type === "navigate") {
              clearTimeout(timer);
              req.destroy();
              res(parsed);
              return;
            }
          }
        }
      });
      // Trigger navigate via MCP right after SSE headers arrive
      setTimeout(() => {
        rawHttpRequest(studioPort, "/mcp", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            jsonrpc: "2.0",
            id: 3,
            method: "tools/call",
            params: { name: "sekans_navigate", arguments: { screen_id: "checkout", viewport: "mobile", reload: true } },
          }),
        }).catch(rej);
      }, 100);
    });
    req.on("error", (e) => {
      if (e.code !== "ECONNRESET") rej(e);
    });
    req.end();
  });
  assert.equal(sseEvent.screen_id, "checkout");
  assert.equal(sseEvent.viewport, "mobile");
  assert.equal(sseEvent.reload, true);

  // 7. Pin CRUD & secret redaction
  const pinCreate = await rawHttpRequest(studioPort, "/api/pins", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      screen_id: "home",
      note: "Check header password=supersecretvalue123",
      page_url: "https://alice:pw@example.test/home?token=abc#sec",
    }),
  });
  assert.equal(pinCreate.status, 201);
  const createdPin = JSON.parse(pinCreate.body).pin;
  assert.ok(!createdPin.note.includes("supersecretvalue123"), `Unredacted note: ${createdPin.note}`);
  assert.equal(createdPin.page_url, "https://example.test/home");

  const reviewPatch = await rawHttpRequest(studioPort, "/api/screens/home/review", {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ status: "approved", check_index: 0, checked: true }),
  });
  assert.equal(reviewPatch.status, 200);
  assert.equal(JSON.parse(reviewPatch.body).review.status, "approved");

  // 8. Reverse Proxy: gzipped HTML injection, headers, redirect, delayed SSE, WS HMR
  const proxHtml = await rawHttpRequest(proxyPort, "/");
  assert.equal(proxHtml.status, 200);
  assert.ok(
    proxHtml.body.includes(`data-sekans-bridge="1" src="http://127.0.0.1:${studioPort}/__sekans/bridge.js"`),
    `Missing injected bridge script in ${label}`
  );
  assert.equal(proxHtml.headers["x-frame-options"], undefined);
  assert.ok(
    (proxHtml.headers["content-security-policy"] || "").includes(`http://127.0.0.1:${studioPort}`),
    `CSP not rewritten in ${label}: ${proxHtml.headers["content-security-policy"]}`
  );
  const cookies = Array.isArray(proxHtml.headers["set-cookie"])
    ? proxHtml.headers["set-cookie"]
    : [proxHtml.headers["set-cookie"]].filter(Boolean);
  assert.equal(cookies.length, 2, `Expected 2 Set-Cookie headers in ${label}`);
  for (const c of cookies) {
    assert.ok(!/\bsecure\b/i.test(c), `Secure attribute remained in ${label}: ${c}`);
  }

  const proxRedir = await rawHttpRequest(proxyPort, "/redirect");
  assert.equal(proxRedir.status, 302);
  assert.equal(proxRedir.headers.location, `http://127.0.0.1:${proxyPort}/next-step`);

  const sseRes = await testDelayedSse(proxyPort);
  assert.ok(sseRes.body.includes("first-chunk") && sseRes.body.includes("second-chunk"));
  assert.ok(
    sseRes.firstChunkMs < sseRes.totalMs - 100,
    `[${label}] SSE was buffered (first=${sseRes.firstChunkMs}ms, total=${sseRes.totalMs}ms)`
  );

  const wsRes = await testWsHmr(proxyPort);
  assert.equal(wsRes.negotiatedProto, "vite-hmr");
  assert.equal(wsRes.text, "echo:ping-hmr");

  ok(`${label}: Studio + Guards + MCP (10 tools) + SSE + Pin CRUD + Gzip/SSE/WS Proxy all passed`);
  return { toolNames, createdPinId: createdPin.id };
}

// =========================================================================
// 2. Live server + proxy + state interchange differential tests
// =========================================================================
console.log("\n=== 2. Live Studio, MCP, SSE, Proxy & State Interchange differential tests ===");
const upstream = await startMockUpstream();
const workDirR = mkdtempSync(join(tmpdir(), "sekans-diff-srv-r-"));
const workDirB = mkdtempSync(join(tmpdir(), "sekans-diff-srv-b-"));

try {
  const toml = `
[project]
name = "DiffApp"
root = "."

[targets.web]
url = "http://127.0.0.1:${upstream.port}"

[[screens]]
id = "home"
group = "Main"
title = "Home"
target = "web"
path = "/"
checklist = ["Loads cleanly"]

[[screens]]
id = "checkout"
group = "Main"
title = "Checkout"
target = "web"
path = "/checkout"
`;
  const cfgR = join(workDirR, "sekans.toml");
  const cfgB = join(workDirB, "sekans.toml");
  writeFileSync(cfgR, toml);
  writeFileSync(cfgB, toml);

  const rustInst = await startSekans(rustBin, cfgR, workDirR);
  const bloodInst = await startSekans(bloodBin, cfgB, workDirB);
  let rustOut, bloodOut;
  try {
    rustOut = await runSuiteAgainst("Rust  (reference)", rustInst);
    bloodOut = await runSuiteAgainst("Blood (rewrite)  ", bloodInst);
  } finally {
    await rustInst.stop();
    await bloodInst.stop();
  }

  // Compare exact MCP tool sets
  assert.deepEqual(bloodOut.toolNames, rustOut.toolNames);
  assert.equal(bloodOut.toolNames.length, 10);
  ok(`MCP tools/list exact 10-tool match: ${bloodOut.toolNames.join(", ")}`);

  // Bidirectional state.json interchange!
  // Copy Blood-written state.json into Rust project and start Rust; copy Rust-written state.json into Blood project and start Blood!
  const rustStateJson = readFileSync(join(workDirR, ".sekans/state.json"), "utf8");
  const bloodStateJson = readFileSync(join(workDirB, ".sekans/state.json"), "utf8");
  writeFileSync(join(workDirR, ".sekans/state.json"), bloodStateJson);
  writeFileSync(join(workDirB, ".sekans/state.json"), rustStateJson);

  const rustReload = await startSekans(rustBin, cfgR, workDirR);
  const bloodReload = await startSekans(bloodBin, cfgB, workDirB);
  try {
    const rBoot = JSON.parse((await rawHttpRequest(rustReload.studioPort, "/api/bootstrap")).body);
    const bBoot = JSON.parse((await rawHttpRequest(bloodReload.studioPort, "/api/bootstrap")).body);

    assert.equal(rBoot.state.pins.length, 1);
    assert.equal(rBoot.state.pins[0].id, bloodOut.createdPinId);
    assert.equal(rBoot.state.reviews.home.status, "approved");

    assert.equal(bBoot.state.pins.length, 1);
    assert.equal(bBoot.state.pins[0].id, rustOut.createdPinId);
    assert.equal(bBoot.state.reviews.home.status, "approved");
    ok("Bidirectional state.json interchange (Blood → Rust and Rust → Blood)");
  } finally {
    await rustReload.stop();
    await bloodReload.stop();
  }
} finally {
  upstream.server.close();
  rmSync(workDirR, { recursive: true, force: true });
  rmSync(workDirB, { recursive: true, force: true });
}

console.log(`\nALL ${passed} LIVE DIFFERENTIAL CHECKS PASSED (Rust ↔ Blood)!\n`);
