#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import { existsSync, realpathSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const pkgRoot = resolve(__dirname, "..");
const ext = process.platform === "win32" ? ".exe" : "";
const selfScriptPath = safeRealpath(fileURLToPath(import.meta.url));

function safeRealpath(p) {
  try {
    return realpathSync(p);
  } catch {
    return resolve(p);
  }
}

function isValidCandidate(p) {
  return Boolean(p) && existsSync(p) && safeRealpath(p) !== selfScriptPath;
}

function resolveBinary() {
  if (isValidCandidate(process.env.SEKANS_BIN)) {
    return process.env.SEKANS_BIN;
  }
  const bloodBin = join(pkgRoot, "blood", `sekans${ext}`);
  if (isValidCandidate(bloodBin)) return bloodBin;

  const releaseBin = join(pkgRoot, "target", "release", `sekans${ext}`);
  if (isValidCandidate(releaseBin)) return releaseBin;

  const debugBin = join(pkgRoot, "target", "debug", `sekans${ext}`);
  if (isValidCandidate(debugBin)) return debugBin;

  // Check PATH (e.g., cargo install --path .), skipping any symlink back to this wrapper
  const whichCmd = process.platform === "win32" ? "where" : "which";
  const whichArgs = process.platform === "win32" ? ["sekans"] : ["-a", "sekans"];
  const found = spawnSync(whichCmd, whichArgs, { encoding: "utf8" });
  if (found.status === 0 && found.stdout) {
    const candidates = found.stdout
      .trim()
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter(Boolean);
    for (const candidate of candidates) {
      if (isValidCandidate(candidate)) {
        return candidate;
      }
    }
  }

  // Fallback: build Blood release binary if blood toolchain is present
  const bloodDir = join(pkgRoot, "blood");
  const bloodCmd = process.env.BLOOD_BIN || join(process.env.HOME || "", ".blood", "bin", `blood${ext}`);
  if (existsSync(bloodDir) && existsSync(bloodCmd)) {
    console.error("[sekans] Local binary not found — building with `blood build --release`…");
    const build = spawnSync(bloodCmd, ["build", "--release", "-o", `sekans${ext}`], {
      cwd: bloodDir,
      stdio: "inherit",
    });
    if (build.status === 0 && existsSync(bloodBin)) {
      return bloodBin;
    }
  }

  // Legacy fallback: build Rust release binary if Cargo.toml is present
  if (existsSync(join(pkgRoot, "Cargo.toml"))) {
    console.error("[sekans] Local binary not found — building with `cargo build --release`…");
    const build = spawnSync("cargo", ["build", "--release"], {
      cwd: pkgRoot,
      stdio: "inherit",
    });
    if (build.status === 0 && existsSync(releaseBin)) {
      return releaseBin;
    }
  }

  console.error(
    "[sekans] Executable binary not found. Please build `blood/sekans` with `blood build --release`."
  );
  process.exit(1);
}

const bin = resolveBinary();
const childEnv = { ...process.env };
if (!childEnv.SEKANS_LIBEXEC_DIR) {
  const inTreeLibexec = join(pkgRoot, "blood", "libexec");
  if (existsSync(join(inTreeLibexec, "axe", "axe"))) {
    childEnv.SEKANS_LIBEXEC_DIR = inTreeLibexec;
  }
}
const res = spawnSync(bin, process.argv.slice(2), {
  cwd: process.cwd(),
  stdio: "inherit",
  env: childEnv,
});

if (res.error) {
  console.error(`[sekans] Failed to launch: ${res.error.message}`);
  process.exit(1);
}
process.exit(res.status ?? 0);
