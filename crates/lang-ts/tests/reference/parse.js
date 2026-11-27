// Reports, for each file path read from standard input, whether the TypeScript compiler's
// parser finds syntax errors in it. Prints one line per file: `1` or `0`, a tab, the
// path, and after another tab the first error message, if any.
//
// The compiler is loaded from the directory in TX0_TYPESCRIPT, or as the package
// `typescript` from Node's usual places.

"use strict";

const fs = require("fs");
const readline = require("readline");

const ts = require(process.env.TX0_TYPESCRIPT || "typescript");

const lines = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
const out = [];
lines.on("line", (path) => {
  if (path === "") {
    return;
  }
  const text = fs.readFileSync(path, "utf8");
  const file = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, false);
  const errors = file.parseDiagnostics;
  const first = errors.length > 0 ? ts.flattenDiagnosticMessageText(errors[0].messageText, " ") : "";
  out.push(`${errors.length > 0 ? 1 : 0}\t${path}\t${first.replace(/\s+/g, " ")}`);
  if (out.length >= 1000) {
    process.stdout.write(out.join("\n") + "\n");
    out.length = 0;
  }
});
lines.on("close", () => {
  if (out.length > 0) {
    process.stdout.write(out.join("\n") + "\n");
  }
});
