#!/usr/bin/env node
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname } from "node:path";

function usage() {
  console.error(
    `Usage: render-homebrew-formula.mjs --version <X.Y.Z> --checksums <SHA256SUMS.txt> [--repo <owner/repo>] [--out <path>]`
  );
}

function parseArgs(argv) {
  const args = { repo: "bilalbayram/sekans" };
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (flag === "-h" || flag === "--help") {
      usage();
      process.exit(0);
    }
    const next = argv[i + 1];
    if (!next || next.startsWith("--")) {
      throw new Error(`Missing value for ${flag}`);
    }
    if (flag === "--version") {
      args.version = next.replace(/^v/, "");
      i++;
    } else if (flag === "--repo") {
      args.repo = next;
      i++;
    } else if (flag === "--checksums") {
      args.checksums = next;
      i++;
    } else if (flag === "--out") {
      args.out = next;
      i++;
    } else {
      throw new Error(`Unknown flag: ${flag}`);
    }
  }
  if (!args.version) throw new Error("--version is required");
  if (!/^[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.]+)?$/.test(args.version)) {
    throw new Error(`Invalid semver version: ${args.version}`);
  }
  if (!args.checksums) throw new Error("--checksums is required");
  if (!/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(args.repo)) {
    throw new Error(`Invalid repo slug: ${args.repo}`);
  }
  return args;
}

function parseChecksums(raw) {
  const map = new Map();
  for (const line of raw.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    const match = trimmed.match(/^([0-9a-fA-F]{64})\s+\*?(.+)$/);
    if (!match) {
      throw new Error(`Unrecognized checksum line: ${trimmed}`);
    }
    const sha = match[1].toLowerCase();
    const filename = match[2].trim().replace(/^\.\//, "");
    map.set(filename, sha);
  }
  return map;
}

export function renderFormula({ version, repo, checksums }) {
  const tag = `v${version}`;
  const baseUrl = `https://github.com/${repo}/releases/download/${tag}`;

  const asset = (target) => {
    const filename = `sekans-${version}-${target}.tar.gz`;
    const sha256 = checksums.get(filename);
    if (!sha256) {
      throw new Error(`Missing checksum for ${filename}`);
    }
    return { url: `${baseUrl}/${filename}`, sha256 };
  };

  const darwinArm64 = asset("darwin-arm64");
  const linuxArm64 = asset("linux-arm64");
  const linuxX86_64 = asset("linux-x86_64");

  return `class Sekans < Formula
  desc "Click what looks wrong in your running app and send it to a coding agent"
  homepage "https://github.com/${repo}"
  version "${version}"
  license :cannot_represent # MITNC-1.0 (source-available)

  on_macos do
    on_arm do
      url "${darwinArm64.url}"
      sha256 "${darwinArm64.sha256}"
    end
  end

  on_linux do
    on_arm do
      url "${linuxArm64.url}"
      sha256 "${linuxArm64.sha256}"
    end

    on_intel do
      url "${linuxX86_64.url}"
      sha256 "${linuxX86_64.sha256}"
    end
  end

  def install
    bin.install "sekans"
  end

  def caveats
    <<~EOS
      For live iOS Simulator streaming on macOS, also install AXe:
        brew install cameroncooke/axe/axe
    EOS
  end

  test do
    assert_match "sekans #{version}", shell_output("#{bin}/sekans --version")
  end
end
`;
}

try {
  const args = parseArgs(process.argv.slice(2));
  const checksums = parseChecksums(readFileSync(args.checksums, "utf8"));
  const formula = renderFormula({
    version: args.version,
    repo: args.repo,
    checksums,
  });

  if (args.out) {
    mkdirSync(dirname(args.out), { recursive: true });
    writeFileSync(args.out, formula, "utf8");
  } else {
    process.stdout.write(formula);
  }
} catch (err) {
  console.error(`error: ${err.message}`);
  usage();
  process.exit(1);
}
