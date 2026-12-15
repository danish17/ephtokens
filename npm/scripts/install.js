#!/usr/bin/env node
"use strict";

const { execFileSync } = require("node:child_process");
const crypto = require("node:crypto");
const fs = require("node:fs");
const https = require("node:https");
const os = require("node:os");
const path = require("node:path");

const pkg = require("../package.json");

function getTarget() {
  const { platform, arch } = process;
  if (platform === "darwin" && arch === "arm64") return { target: "aarch64-apple-darwin", ext: "tar.gz" };
  if (platform === "darwin" && arch === "x64") return { target: "x86_64-apple-darwin", ext: "tar.gz" };
  if (platform === "linux" && arch === "x64") return { target: "x86_64-unknown-linux-gnu", ext: "tar.gz" };
  if (platform === "linux" && arch === "arm64") return { target: "aarch64-unknown-linux-gnu", ext: "tar.gz" };
  if (platform === "win32" && arch === "x64") return { target: "x86_64-pc-windows-msvc", ext: "zip" };
  throw new Error(`Unsupported platform/arch: ${platform}/${arch}`);
}

function download(url, dest) {
  return new Promise((resolve, reject) => {
    const req = (targetUrl, redirects = 0) => {
      if (redirects > 5) return reject(new Error("Too many redirects"));
      https
        .get(targetUrl, { headers: { "User-Agent": "ephtokens-npm" } }, (res) => {
          if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
            return req(res.headers.location, redirects + 1);
          }
          if (res.statusCode !== 200) {
            return reject(new Error(`HTTP ${res.statusCode} fetching ${targetUrl}`));
          }
          const out = fs.createWriteStream(dest);
          res.pipe(out);
          out.on("finish", () => out.close(resolve));
          out.on("error", reject);
        })
        .on("error", reject);
    };
    req(url);
  });
}

async function install() {
  const { target, ext } = getTarget();
  const archive = `ephtokens-${target}.${ext}`;
  const baseUrl = `https://github.com/danish17/ephtokens/releases/download/v${pkg.version}`;

  const vendorDir = path.join(__dirname, "..", "vendor");
  const binName = process.platform === "win32" ? "eph.exe" : "eph";
  const binDest = path.join(vendorDir, binName);
  if (fs.existsSync(binDest)) return;

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "ephtokens-"));
  const archivePath = path.join(tmpDir, archive);
  const checksumPath = path.join(tmpDir, "checksums.txt");

  try {
    await download(`${baseUrl}/${archive}`, archivePath);
    await download(`${baseUrl}/checksums.txt`, checksumPath);

    const checksums = fs.readFileSync(checksumPath, "utf8");
    const line = checksums.split(/\r?\n/).find((l) => l.trim().endsWith(archive));
    if (!line) throw new Error(`Checksum missing for ${archive}`);
    const expected = line.trim().split(/\s+/)[0];
    const actual = crypto.createHash("sha256").update(fs.readFileSync(archivePath)).digest("hex");
    if (expected !== actual) {
      throw new Error(`Checksum mismatch for ${archive}`);
    }

    fs.mkdirSync(vendorDir, { recursive: true });
    if (ext === "tar.gz") {
      execFileSync("tar", ["-xzf", archivePath, "-C", vendorDir]);
      fs.chmodSync(binDest, 0o755);
    } else {
      execFileSync("powershell", [
        "-NoProfile",
        "-Command",
        `Expand-Archive -Path '${archivePath}' -DestinationPath '${vendorDir}' -Force`,
      ]);
    }
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

if (require.main === module) {
  install().catch((err) => {
    console.warn(`ephtokens postinstall warning: ${err.message}`);
    console.warn("Binary will be downloaded on first run, or install via: cargo install ephtokens");
  });
}

module.exports = { install };
