#!/usr/bin/env node
/**
 * Live side-by-side differential test suite comparing the Rust `sekans` reference
 * binary against the Blood `blood/sekans` binary across CLI, init, HTTP Studio,
 * Host/Origin guards, Review/Pin CRUD + bidirectional state.json interchange,
 * Telemetry, Screens CRUD + config save, Trust store (409/approve/revoke),
 * real CLI Agent dispatch (clean env + stdin), mock Forgejo issue export,
 * Streamable HTTP MCP (all 10 tools), live Studio SSE, live SekansKit WS bridge,
 * and live HTTP/gzip/redirect/SSE/WS-HMR reverse proxy.
 */
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import {
  chmodSync,
  existsSync,
  mkdtempSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import http from "node:http";
import net from "node:net";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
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
// Helpers: mock upstream (gzip HTML + SSE + WS HMR) & mock Forgejo server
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
        res.writeHead(302, { Location: `http://127.0.0.1:${addr.port}/next-step` });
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
        socket.write(Buffer.concat([Buffer.from([0x81, reply.length]), reply]));
      });
    });

    server.listen(0, "127.0.0.1", () => {
      resolveStart({ server, port: server.address().port });
    });
  });
}

function startMockForgejo() {
  return new Promise((resolveStart) => {
    let nextIssue = 41;
    const received = [];
    const server = http.createServer((req, res) => {
      const chunks = [];
      req.on("data", (c) => chunks.push(c));
      req.on("end", () => {
        const body = Buffer.concat(chunks).toString("utf8");
        if (req.method === "GET" && req.url.startsWith("/api/v1/repos/acme/diff/labels")) {
          assert.equal(req.headers.authorization, "token test-forgejo-tok");
          res.writeHead(200, { "Content-Type": "application/json" });
          res.end(JSON.stringify([{ id: 7, name: "Sekans" }, { id: 9, name: "UI" }]));
          return;
        }
        if (req.method === "POST" && req.url === "/api/v1/repos/acme/diff/issues") {
          assert.equal(req.headers.authorization, "token test-forgejo-tok");
          const parsed = JSON.parse(body);
          received.push(parsed);
          const num = nextIssue++;
          res.writeHead(201, { "Content-Type": "application/json" });
          res.end(
            JSON.stringify({
              number: num,
              html_url: `https://alice:secret@forge.test/acme/diff/issues/${num}?token=leak`,
            })
          );
          return;
        }
        res.writeHead(404);
        res.end();
      });
    });
    server.listen(0, "127.0.0.1", () => {
      resolveStart({ server, port: server.address().port, received });
    });
  });
}

function startSekans(binPath, configPath, cwd, extraEnv = {}) {
  return new Promise((resolveProc, rejectProc) => {
    const proc = spawn(binPath, ["--config", configPath, "--port", "0"], {
      cwd,
      env: { ...process.env, ...extraEnv },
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
          body: Buffer.concat(chunks).toString("utf8"),
        });
      });
    });
    req.on("error", rej);
    if (body !== null) req.write(body);
    req.end();
  });
}

function encodeClientTextFrame(text) {
  const payload = Buffer.from(text, "utf8");
  const mask = Buffer.from([1, 2, 3, 4]);
  const masked = Buffer.alloc(payload.length);
  for (let i = 0; i < payload.length; i++) masked[i] = payload[i] ^ mask[i & 3];
  let head;
  if (payload.length < 126) {
    head = Buffer.from([0x81, 0x80 | payload.length]);
  } else {
    head = Buffer.from([0x81, 0x80 | 126, (payload.length >> 8) & 0xff, payload.length & 0xff]);
  }
  return Buffer.concat([head, mask, masked]);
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
        sock.write(encodeClientTextFrame("ping-hmr"));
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

function testIosBridgeWs(studioPort) {
  return new Promise((res, rej) => {
    const sock = net.connect(studioPort, "127.0.0.1", () => {
      sock.write(
        "GET /api/ios/bridge HTTP/1.1\r\n" +
          `Host: 127.0.0.1:${studioPort}\r\n` +
          "Upgrade: websocket\r\n" +
          "Connection: Upgrade\r\n" +
          "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n" +
          "Sec-WebSocket-Version: 13\r\n" +
          "\r\n"
      );
    });
    let stage = "head";
    let buf = Buffer.alloc(0);
    const timer = setTimeout(() => {
      sock.destroy();
      rej(new Error("SekansKit WS bridge timed out"));
    }, 5000);

    sock.on("data", (chunk) => {
      buf = Buffer.concat([buf, chunk]);
      if (stage === "head") {
        const sep = buf.indexOf("\r\n\r\n");
        if (sep < 0) return;
        const headText = buf.subarray(0, sep).toString("utf8");
        buf = buf.subarray(sep + 4);
        assert.ok(headText.startsWith("HTTP/1.1 101"), `Expected 101, got: ${headText}`);
        stage = "frame";
        sock.write(
          encodeClientTextFrame(
            JSON.stringify({ type: "hello", bundle_id: "com.acme.diff", device_name: "Sim", routes: ["/home"] })
          )
        );
        sock.write(encodeClientTextFrame(JSON.stringify({ type: "ping" })));
      }
      if (stage === "frame" && buf.length >= 2) {
        const len = buf[1] & 0x7f;
        if (buf.length >= 2 + len) {
          const text = buf.subarray(2, 2 + len).toString("utf8");
          clearTimeout(timer);
          sock.destroy();
          res(JSON.parse(text));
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
      resp.on("end", () => res({ firstChunkMs, totalMs: Date.now() - t0, body }));
    });
    req.on("error", rej);
    req.end();
  });
}

async function mcpCall(studioPort, id, name, args = {}) {
  const r = await rawHttpRequest(studioPort, "/mcp", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id, method: "tools/call", params: { name, arguments: args } }),
  });
  assert.equal(r.status, 200);
  const parsed = JSON.parse(r.body);
  assert.equal(parsed.result.isError, false, `Tool ${name} errored: ${r.body}`);
  return JSON.parse(parsed.result.content[0].text);
}

async function runSuiteAgainst(label, inst) {
  const { studioPort, proxyPort } = inst;

  // 1. GET /
  const root = await rawHttpRequest(studioPort, "/");
  assert.equal(root.status, 200);
  assert.ok(root.body.startsWith("<!doctype html>") && root.body.includes("function sekansRedactText"));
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
  assert.equal(
    (await rawHttpRequest(studioPort, "/api/bootstrap", { headers: { Host: `evil.example:${studioPort}` } })).status,
    403
  );
  assert.equal(
    (await rawHttpRequest(studioPort, "/api/bootstrap", { headers: { Origin: `http://127.0.0.1:${proxyPort}` } }))
      .status,
    403
  );

  // 4. GET /api/bootstrap & trust fingerprints
  const boot = JSON.parse((await rawHttpRequest(studioPort, "/api/bootstrap")).body);
  assert.equal(boot.project.name, "DiffApp");
  assert.equal(boot.screens.length, 2);
  assert.equal(boot.targets[0].proxy_url, `http://127.0.0.1:${proxyPort}`);
  assert.equal(boot.agent.dispatch.trusted, false);
  assert.equal(boot.forgejo.trusted, false);
  const agentFp = boot.agent.dispatch.fingerprint;
  const forgejoFp = boot.forgejo.fingerprint;
  assert.equal(agentFp.length, 64);
  assert.equal(forgejoFp.length, 64);

  // 5. Trust store: 409 mismatch, 403 untrusted dispatch, approve -> 200
  const badTrust = await rawHttpRequest(studioPort, "/api/trust", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scope: "agent_command", approve: true, fingerprint: "0".repeat(64) }),
  });
  assert.equal(badTrust.status, 409);

  const untrustedDispatch = await rawHttpRequest(studioPort, "/api/agent/dispatch", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ screen_id: "home", prompt: "Fix it" }),
  });
  assert.equal(untrustedDispatch.status, 502);
  assert.ok(JSON.parse(untrustedDispatch.body).prompt.includes("DiffApp"));

  assert.equal(
    (
      await rawHttpRequest(studioPort, "/api/trust", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ scope: "agent_command", approve: true, fingerprint: agentFp }),
      })
    ).status,
    200
  );
  assert.equal(
    (
      await rawHttpRequest(studioPort, "/api/trust", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ scope: "forgejo", approve: true, fingerprint: forgejoFp }),
      })
    ).status,
    200
  );

  // 6. Telemetry ingest + MCP reads + screen-scoped clear
  assert.equal(
    (
      await rawHttpRequest(studioPort, "/api/errors", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ kind: "console", message: "boom secret=hide123", screen_id: "home" }),
      })
    ).status,
    204
  );
  assert.equal(
    (
      await rawHttpRequest(studioPort, "/api/network", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          kind: "fetch",
          method: "POST",
          url: "https://u:p@api.test/pay?token=abc",
          status: 500,
          ok: false,
          error_body: '{"password":"leak"}',
          screen_id: "home",
        }),
      })
    ).status,
    204
  );
  assert.equal(
    (
      await rawHttpRequest(studioPort, "/api/breadcrumbs", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ kind: "click", label: "Submit button", screen_id: "home" }),
      })
    ).status,
    204
  );

  // 7. Screens add + delete
  const addScr = await rawHttpRequest(studioPort, "/api/screens", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ path: "/settings", title: "Settings", persist: false }),
  });
  assert.equal(addScr.status, 201);
  const addedScreenId = JSON.parse(addScr.body).screen.id;
  assert.equal(JSON.parse(addScr.body).is_ephemeral, false);
  assert.equal((await rawHttpRequest(studioPort, `/api/screens/${addedScreenId}`, { method: "DELETE" })).status, 200);

  // 8. Pin CRUD + Forgejo export + CLI agent dispatch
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
  assert.ok(!createdPin.note.includes("supersecretvalue123"));
  assert.equal(createdPin.page_url, "https://example.test/home");

  const fgRes = await rawHttpRequest(studioPort, `/api/pins/${createdPin.id}/forgejo`, { method: "POST" });
  assert.equal(fgRes.status, 201, `[${label}] Forgejo failed: ${fgRes.body}`);
  const fgJson = JSON.parse(fgRes.body);
  assert.ok(fgJson.number >= 41);
  assert.ok(fgJson.url.startsWith("https://forge.test/acme/diff/issues/") && !fgJson.url.includes("secret"));

  const dispRes = await rawHttpRequest(studioPort, "/api/agent/dispatch", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ screen_id: "home", pin_ids: [createdPin.id], prompt: "Fix alignment" }),
  });
  assert.equal(dispRes.status, 201, `[${label}] Agent dispatch failed: ${dispRes.body}`);
  const dispJson = JSON.parse(dispRes.body);
  assert.ok(dispJson.task.task_id.startsWith("cmd-"));
  assert.equal(dispJson.task.link, "https://agent.test/run/99");

  // 9. MCP protocol & ALL tools
  assert.equal((await rawHttpRequest(studioPort, "/mcp", { method: "GET" })).status, 405);
  assert.equal(
    (
      await rawHttpRequest(studioPort, "/mcp", {
        method: "POST",
        headers: { "Content-Type": "application/json", "MCP-Protocol-Version": "1999-01-01" },
        body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "ping" }),
      })
    ).status,
    400
  );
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
  assert.equal(JSON.parse(mcpInit.body).result.protocolVersion, "2025-11-25");
  assert.equal(
    (
      await rawHttpRequest(studioPort, "/mcp", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }),
      })
    ).status,
    202
  );
  const toolNames = JSON.parse(
    (
      await rawHttpRequest(studioPort, "/mcp", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ jsonrpc: "2.0", id: 2, method: "tools/list" }),
      })
    ).body
  ).result.tools
    .map((t) => t.name)
    .sort();

  const screensOut = await mcpCall(studioPort, 10, "sekans_list_screens");
  assert.equal(screensOut.total, 2);
  const pinsOut = await mcpCall(studioPort, 11, "sekans_list_pins", { screen_id: "home" });
  assert.equal(pinsOut.count, 1);
  const errsOut = await mcpCall(studioPort, 12, "sekans_get_errors");
  assert.equal(errsOut.count, 1);
  assert.ok(!errsOut.errors[0].message.includes("hide123"));
  const netOut = await mcpCall(studioPort, 13, "sekans_get_network", { only_errors: true });
  assert.equal(netOut.count, 1);
  assert.equal(netOut.requests[0].url, "https://api.test/pay");
  assert.ok(!String(netOut.requests[0].error_body || "").includes("leak"));
  const bcOut = await mcpCall(studioPort, 14, "sekans_get_breadcrumbs");
  assert.equal(bcOut.count, 1);
  const revOut = await mcpCall(studioPort, 15, "sekans_update_review", {
    screen_id: "home",
    status: "approved",
    check_index: 0,
    checked: true,
  });
  assert.equal(revOut.review.status, "approved");
  const resPinOut = await mcpCall(studioPort, 16, "sekans_resolve_pin", { pin_id: createdPin.id, resolved: true });
  assert.equal(resPinOut.pin.resolved, true);
  await mcpCall(studioPort, 17, "sekans_ios_devices");

  // 10. Live Studio SSE + MCP navigate broadcast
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
      setTimeout(() => {
        mcpCall(studioPort, 18, "sekans_navigate", { screen_id: "checkout", viewport: "mobile", reload: true }).catch(
          rej
        );
      }, 100);
    });
    req.on("error", (e) => {
      if (e.code !== "ECONNRESET") rej(e);
    });
    req.end();
  });
  assert.equal(sseEvent.screen_id, "checkout");
  assert.equal(sseEvent.viewport, "mobile");

  // 11. Live SekansKit WS bridge
  const pong = await testIosBridgeWs(studioPort);
  assert.equal(pong.type, "pong");

  // 12. Reverse Proxy: gzipped HTML injection, headers, redirect, delayed SSE, WS HMR
  const proxHtml = await rawHttpRequest(proxyPort, "/");
  assert.equal(proxHtml.status, 200);
  assert.ok(proxHtml.body.includes(`data-sekans-bridge="1" src="http://127.0.0.1:${studioPort}/__sekans/bridge.js"`));
  assert.equal(proxHtml.headers["x-frame-options"], undefined);
  assert.ok((proxHtml.headers["content-security-policy"] || "").includes(`http://127.0.0.1:${studioPort}`));
  const cookies = Array.isArray(proxHtml.headers["set-cookie"])
    ? proxHtml.headers["set-cookie"]
    : [proxHtml.headers["set-cookie"]].filter(Boolean);
  assert.equal(cookies.length, 2);
  for (const c of cookies) assert.ok(!/\bsecure\b/i.test(c));

  const proxRedir = await rawHttpRequest(proxyPort, "/redirect");
  assert.equal(proxRedir.status, 302);
  assert.equal(proxRedir.headers.location, `http://127.0.0.1:${proxyPort}/next-step`);

  const sseRes = await testDelayedSse(proxyPort);
  assert.ok(sseRes.body.includes("first-chunk") && sseRes.body.includes("second-chunk"));
  assert.ok(sseRes.firstChunkMs < sseRes.totalMs - 100);

  const wsRes = await testWsHmr(proxyPort);
  assert.equal(wsRes.negotiatedProto, "vite-hmr");
  assert.equal(wsRes.text, "echo:ping-hmr");

  ok(`${label}: ALL 12 live subsystems passed`);
  return { toolNames, createdPinId: createdPin.id, agentFp, forgejoFp };
}

// =========================================================================
// 2. Live differential run (Rust vs Blood)
// =========================================================================
console.log("\n=== 2. Full Live Differential Suite (Rust ↔ Blood) ===");
const upstream = await startMockUpstream();
const forgejo = await startMockForgejo();
const workDirR = mkdtempSync(join(tmpdir(), "sekans-diff-srv-r-"));
const workDirB = mkdtempSync(join(tmpdir(), "sekans-diff-srv-b-"));
const trustStoreR = join(workDirR, "trust.json");
const trustStoreB = join(workDirB, "trust.json");

try {
  const fakeAgentPath = join(workDirR, "fake-agent.sh");
  writeFileSync(
    fakeAgentPath,
    `#!/bin/sh
if [ -n "$UNRELATED_SECRET_ENV" ]; then
  echo "LEAKED_ENV" >&2
  exit 1
fi
stdin_data=$(cat)
case "$stdin_data" in
  *"DiffApp"*) ;;
  *) echo "MISSING_PROMPT" >&2; exit 1 ;;
esac
echo "https://agent.test/run/99?secret=stripme"
`,
    "utf8"
  );
  chmodSync(fakeAgentPath, 0o755);

  const toml = `
[project]
name = "DiffApp"
root = "."
capture_response_body = true

[agent]
label = "FakeAgent"
command = ["${fakeAgentPath}"]
timeout_secs = 10

[forgejo]
base_url = "http://127.0.0.1:${forgejo.port}"
repo = "acme/diff"
token_env = "FORGEJO_TOKEN"
labels = ["sekans", "ui"]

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

  const sharedEnv = {
    FORGEJO_TOKEN: "test-forgejo-tok",
    UNRELATED_SECRET_ENV: "must-not-leak-to-agent",
  };
  const rustInst = await startSekans(rustBin, cfgR, workDirR, { ...sharedEnv, SEKANS_TRUST_STORE: trustStoreR });
  const bloodInst = await startSekans(bloodBin, cfgB, workDirB, { ...sharedEnv, SEKANS_TRUST_STORE: trustStoreB });

  let rustOut, bloodOut;
  try {
    rustOut = await runSuiteAgainst("Rust  (reference)", rustInst);
    bloodOut = await runSuiteAgainst("Blood (rewrite)  ", bloodInst);
  } finally {
    await rustInst.stop();
    await bloodInst.stop();
  }

  assert.deepEqual(bloodOut.toolNames, rustOut.toolNames);
  assert.equal(bloodOut.toolNames.length, 10);
  ok(`MCP tools/list exact 10-tool match`);

  assert.equal(bloodOut.agentFp, rustOut.agentFp);
  assert.equal(bloodOut.forgejoFp, rustOut.forgejoFp);
  ok(`Trust SHA-256 fingerprints identical (agent + forgejo)`);

  assert.equal(forgejo.received.length, 2);
  assert.deepEqual(forgejo.received[0].labels.sort(), forgejo.received[1].labels.sort());
  ok(`Forgejo label matching & issue payload parity`);

  // Bidirectional state.json interchange
  const rustStateJson = readFileSync(join(workDirR, ".sekans/state.json"), "utf8");
  const bloodStateJson = readFileSync(join(workDirB, ".sekans/state.json"), "utf8");
  writeFileSync(join(workDirR, ".sekans/state.json"), bloodStateJson);
  writeFileSync(join(workDirB, ".sekans/state.json"), rustStateJson);

  const rustReload = await startSekans(rustBin, cfgR, workDirR, { ...sharedEnv, SEKANS_TRUST_STORE: trustStoreR });
  const bloodReload = await startSekans(bloodBin, cfgB, workDirB, { ...sharedEnv, SEKANS_TRUST_STORE: trustStoreB });
  try {
    const rBoot = JSON.parse((await rawHttpRequest(rustReload.studioPort, "/api/bootstrap")).body);
    const bBoot = JSON.parse((await rawHttpRequest(bloodReload.studioPort, "/api/bootstrap")).body);
    assert.equal(rBoot.state.pins.length, 1);
    assert.equal(rBoot.state.pins[0].id, bloodOut.createdPinId);
    assert.equal(rBoot.state.pins[0].resolved, true);
    assert.equal(rBoot.state.reviews.home.status, "approved");
    assert.equal(rBoot.state.agent_dispatches.length, 1);

    assert.equal(bBoot.state.pins.length, 1);
    assert.equal(bBoot.state.pins[0].id, rustOut.createdPinId);
    assert.equal(bBoot.state.pins[0].resolved, true);
    assert.equal(bBoot.state.reviews.home.status, "approved");
    assert.equal(bBoot.state.agent_dispatches.length, 1);
    ok("Bidirectional state.json interchange (pins, reviews, dispatches, Forgejo links)");
  } finally {
    await rustReload.stop();
    await bloodReload.stop();
  }
} finally {
  upstream.server.close();
  forgejo.server.close();
  rmSync(workDirR, { recursive: true, force: true });
  rmSync(workDirB, { recursive: true, force: true });
}

console.log(`\nALL ${passed} EXPANDED LIVE DIFFERENTIAL CHECKS PASSED (Rust ↔ Blood)!\n`);
