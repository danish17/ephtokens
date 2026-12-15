#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const binName = process.platform === "win32" ? "eph.exe" : "eph";
const binPath = path.join(__dirname, "..", "vendor", binName);

async function main() {
  if (!fs.existsSync(binPath)) {
    const { install } = require("../scripts/install");
    await install();
  }

  const result = spawnSync(binPath, process.argv.slice(2), {
    stdio: "inherit",
  });

  if (result.error) {
    console.error(`Failed to launch eph: ${result.error.message}`);
    process.exit(1);
  }
  process.exit(result.status ?? 1);
}

main().catch((err) => {
  console.error(err.message || err);
  process.exit(1);
});
