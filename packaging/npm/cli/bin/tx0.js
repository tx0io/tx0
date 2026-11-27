#!/usr/bin/env node
// Runs the tx0 binary from the platform package that npm installed next to this one.
//
// Where Node can (process.execve, Node 22.15 and later, not on Windows), the binary
// replaces this process: no Node process stays around while tx0 runs, and signals and
// exit codes need no forwarding. The binary is looked up next to this package first,
// which is where npm, pnpm and yarn put it, so the common case loads no module.
"use strict";

const packages = {
  "linux-x64": "linux-x64",
  "linux-arm64": "linux-arm64",
  "darwin-x64": "darwin-x64",
  "darwin-arm64": "darwin-arm64",
  "win32-x64": "win32-x64",
  "win32-arm64": "win32-arm64",
};

function fail(message) {
  process.stderr.write(`tx0: ${message}\n`);
  process.exit(3);
}

function binary() {
  if (process.env.TX0_BINARY) return process.env.TX0_BINARY;
  const key = `${process.platform}-${process.arch}`;
  const name = packages[key];
  if (!name) fail(`no build for ${key}. Other ways to install: https://tx0.io`);
  const exe = process.platform === "win32" ? "tx0.exe" : "tx0";
  // node_modules/@tx0/cli/bin/tx0.js -> node_modules/@tx0/<platform>/bin/tx0
  const sibling = `${__dirname}/../../${name}/bin/${exe}`;
  if (executable(sibling)) return sibling;
  try {
    return require.resolve(`@tx0/${name}/bin/${exe}`);
  } catch {
    fail(
      `the package @tx0/${name} is not installed. It is an optional dependency of @tx0/cli; ` +
        "reinstall without --no-optional (or --omit=optional), or see https://tx0.io",
    );
  }
}

function executable(path) {
  const fs = require("node:fs");
  try {
    fs.accessSync(path, process.platform === "win32" ? fs.constants.F_OK : fs.constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

const path = binary();
const args = process.argv.slice(2);
// A failed execve ends Node with an abort, so it is only tried on a file that exists and
// may be executed.
if (typeof process.execve === "function" && process.platform !== "win32" && executable(path)) {
  process.execve(path, [path, ...args], process.env);
}
const result = require("node:child_process").spawnSync(path, args, { stdio: "inherit" });
if (result.error) fail(`could not run ${path}: ${result.error.message}`);
if (result.signal) process.kill(process.pid, result.signal);
process.exit(result.status ?? 3);
