#!/usr/bin/env node
// Runs the tx0 binary from the platform package that npm installed next to this one.
"use strict";
const { spawnSync } = require("node:child_process");

const packages = {
  "linux-x64": "@tx0/linux-x64",
  "linux-arm64": "@tx0/linux-arm64",
  "darwin-x64": "@tx0/darwin-x64",
  "darwin-arm64": "@tx0/darwin-arm64",
  "win32-x64": "@tx0/win32-x64",
  "win32-arm64": "@tx0/win32-arm64",
};

function binary() {
  if (process.env.TX0_BINARY) return process.env.TX0_BINARY;
  const key = `${process.platform}-${process.arch}`;
  const pkg = packages[key];
  if (!pkg) {
    throw new Error(`tx0: no build for ${key}. Other ways to install: https://tx0.io`);
  }
  const exe = process.platform === "win32" ? "tx0.exe" : "tx0";
  try {
    return require.resolve(`${pkg}/bin/${exe}`);
  } catch {
    throw new Error(
      `tx0: the package ${pkg} is not installed. It is an optional dependency of tx0; ` +
        "reinstall without --no-optional (or --omit=optional), or see https://tx0.io",
    );
  }
}

let path;
try {
  path = binary();
} catch (err) {
  console.error(err.message);
  process.exit(3);
}
const result = spawnSync(path, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  console.error(`tx0: could not run ${path}: ${result.error.message}`);
  process.exit(3);
}
if (result.signal) process.kill(process.pid, result.signal);
process.exit(result.status ?? 3);
