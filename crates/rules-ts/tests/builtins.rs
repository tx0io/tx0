//! Literals written the long way and built-ins called the old way.

mod common;
mod fixes;

use common::{example, rule};
use tx0_rule::testing::run;
use tx0_ts::Dialect;
use tx0_ts_rules::pack_with;

/// Checks a rule on an annotated example in JavaScript, for syntax that TypeScript rejects.
fn js_example(name: &str, text: &str) {
    // The parser reports these legacy forms as errors, which strict code makes them.
    let setup = tx0_rule::testing::Setup { path: "a.js", ..tx0_rule::testing::Setup::default() };
    common::example_in(name, Dialect::JAVASCRIPT, &setup, &[], text);
}
use tx0_diagnostics::Applicability;
use tx0_diagnostics::Applicability::Unsafe;

#[test]
fn legacy_octal_number() {
    js_example(
        "legacy-octal-number",
        "var mode = 0755; // want \"`0755` is read as octal\"\nvar code = 089; // want \"`089` is decimal despite\"\nvar fine = 0o755 + 0 + 0.5;\n",
    );
    let (out, applicabilities) =
        fixes::fixed_in(tx0_ts::Dialect::JAVASCRIPT, "legacy-octal-number", "var a = 017;\n");
    assert_eq!((out.as_str(), applicabilities), ("var a = 0o17;\n", vec![Unsafe]));
}

#[test]
fn redundant_escape() {
    example(
        "redundant-escape",
        r#"
export const a = "\d+"; // want "the backslash does nothing"
export const b = '\"'; // want "the backslash does nothing"
export const c = "\n\t\\\"\u0041\x41";
export const d = `price: \$5 \` ok`;
export const e = "<\/script>";
export const f = String.raw`\d`;
"#,
    );
    let (out, applicabilities) = fixes::fixed("redundant-escape", "const a = \"\\d\";\n");
    assert_eq!((out.as_str(), applicabilities), ("const a = \"d\";\n", vec![Unsafe]));
}

#[test]
fn legacy_octal_escape() {
    js_example(
        "legacy-octal-escape",
        "var copyright = \"\\251 2024\"; // want \"legacy octal escape\"\nvar nul = \"\\0\";\nvar eight = \"\\8\"; // want \"legacy octal escape\"\n",
    );
}

#[test]
fn line_continuation_string() {
    let text = "export const long = \"first part \\\nsecond part\";\nexport const fine = \"one line\";\n";
    let report =
        run(&pack_with(Dialect::TYPESCRIPT, Vec::new()), rule("line-continuation-string").as_ref(), text);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].message, "this string continues on the next line after a backslash");
}

#[test]
fn rename_to_same_name() {
    example(
        "rename-to-same-name",
        r#"
import { readFile as readFile, writeFile as write } from "fs"; // want "`readFile` is renamed to itself"
const { size: size, mode: m } = { size: 1, mode: 2 }; // want "`size` is renamed to itself"
export { write as write, m }; // want "`write` is renamed to itself"
export const all = [readFile, size];
"#,
    );
    let (out, applicabilities) =
        fixes::fixed("rename-to-same-name", "import { a as a } from \"m\";\nconst { b: b = 1 } = o;\n");
    assert_eq!(out, "import { a } from \"m\";\nconst { b = 1 } = o;\n");
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}

#[test]
fn object_shorthand() {
    example(
        "object-shorthand",
        r#"
export function make(name: string, age: number, __proto__: object) {
  return { name: name, years: age, age, __proto__: __proto__ }; // want "`name: name` can be written `name`"
}

export function short(name: string) {
  return { name };
}
"#,
    );
}

#[test]
fn redundant_computed_key() {
    example(
        "redundant-computed-key",
        r#"
export const a = { ["name"]: 1, [key]: 4 }; // want "computes a key"
export class K {
  ["constructor"]() {
    return 1;
  }
}
declare const key: string;
"#,
    );
    let (out, applicabilities) = fixes::fixed("redundant-computed-key", "const a = { ['x']: 1 };\n");
    assert_eq!((out.as_str(), applicabilities), ("const a = { 'x': 1 };\n", vec![Unsafe]));
}

#[test]
fn array_literal_candidate() {
    example(
        "array-literal-candidate",
        r#"
export const a = new Array(1, 2, 3); // want "builds an array that a literal writes"
export const b = Array(); // want "builds an array that a literal writes"
export const c = new Array(10);
export const d = Array.from("abc");
"#,
    );
    let (out, applicabilities) =
        fixes::fixed("array-literal-candidate", "const a = new Array<number>();\nconst b = Array(1, 2);\n");
    assert_eq!((out.as_str(), applicabilities), ("const a = [];\nconst b = [1, 2];\n", vec![Unsafe, Unsafe]));
}

#[test]
fn object_constructor_call() {
    example(
        "object-constructor-call",
        r#"
export const a = new Object(); // want "`new Object()` builds an empty object"
export const b = Object(); // want "`Object()` builds an empty object"
export const c = Object.create(null);
export const d = new Object(c);
"#,
    );
    let (out, applicabilities) =
        fixes::fixed("object-constructor-call", "const a = new Object();\nconst f = () => new Object();\n");
    assert_eq!(out, "const a = {};\nconst f = () => ({});\n");
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}

#[test]
fn arguments_object() {
    example(
        "arguments-object",
        r#"
export function sum() {
  let total = 0;
  for (const n of arguments) { // want "`arguments` is read here"
    total += n;
  }
  return total;
}
export function named(...args: number[]) {
  return args.length;
}
export function legacy() {
  return arguments.callee;
}
"#,
    );
}

#[test]
fn call_with_same_this() {
    example(
        "call-with-same-this",
        r#"
export function run(obj: { method(a: number): void }, fn: (a: number) => void) {
  obj.method.call(obj, 1); // want "`.call` passes the `this`"
  fn.call(undefined, 2); // want "`.call` passes the `this`"
  obj.method.apply(obj, [3]); // want "`.apply` passes the `this`"
  obj.method.call(other, 4);
  fn.call(null, 5);
}
declare const other: object;
"#,
    );
    let (out, applicabilities) = fixes::fixed("call-with-same-this", "obj.m.call(obj, 1, 2);\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "obj.m(1, 2);\n");
}

#[test]
fn apply_for_spread() {
    example(
        "apply-for-spread",
        r#"
export function run(fn: (...a: number[]) => void, args: number[], obj: { m(...a: number[]): void }) {
  fn.apply(null, args); // want "`.apply` spreads an array of arguments"
  obj.m.apply(obj, args); // want "`.apply` spreads an array of arguments"
  fn.apply(obj, args);
}
"#,
    );
}

#[test]
fn object_assign_copy() {
    example(
        "object-assign-copy",
        r#"
export function merge(defaults: object, options: object, target: object) {
  const a = Object.assign({}, defaults, options); // want "copies into a fresh object"
  const b = Object.assign(target, options);
  return [a, b];
}
"#,
    );
    let (out, applicabilities) =
        fixes::fixed("object-assign-copy", "const a = Object.assign({ x: 1 }, b);\n");
    assert_eq!((out.as_str(), applicabilities), ("const a = { x: 1, ...b };\n", vec![Unsafe]));
}

#[test]
fn has_own_property_call() {
    example(
        "has-own-property-call",
        r#"
export function has(obj: object, key: string) {
  return Object.prototype.hasOwnProperty.call(obj, key); // want "borrows `hasOwnProperty`"
}

export function hasOwn(obj: object, key: string) {
  return Object.hasOwn(obj, key);
}
"#,
    );
}

#[test]
fn date_for_timestamp() {
    example(
        "date-for-timestamp",
        r#"
export const a = new Date().getTime(); // want "`Date.now()` returns it"
export const b = +new Date(); // want "`Date.now()` returns it"
export const c = new Date(0).getTime();
"#,
    );
    let (out, applicabilities) = fixes::fixed("date-for-timestamp", "const a = new Date().valueOf();\n");
    assert_eq!((out.as_str(), applicabilities), ("const a = Date.now();\n", vec![Unsafe]));
}

#[test]
fn map_then_flat() {
    example(
        "map-then-flat",
        r#"
export function pairs(items: number[][]) {
  const a = items.map((x) => x).flat(); // want "can be written `.flatMap(...)`"
  const b = items.map((x) => x).flat(2);
  return [a, b];
}
"#,
    );
    let (out, applicabilities) = fixes::fixed("map-then-flat", "const a = xs.map(f).flat();\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const a = xs.flatMap(f);\n");
}

#[test]
fn trim_left_right() {
    example(
        "trim-left-right",
        r#"
export const a = " x ".trimLeft(); // want "`trimLeft` is a legacy name"
export const b = " x ".trimStart();
"#,
    );
}

#[test]
fn global_number_function() {
    example(
        "global-number-function",
        r#"
export const a = parseInt("10", 10); // want "`parseInt` is also `Number.parseInt`"
export const b = Number.parseFloat("1.5");
export const c = isNaN(a);
"#,
    );
}

#[test]
fn math_pow_call() {
    example(
        "math-pow-call",
        r#"
export const a = Math.pow(2, 10); // want "can be written with `**`"
export const b = Math.max(2, 10);
"#,
    );
    let (out, applicabilities) = fixes::fixed(
        "math-pow-call",
        "const a = Math.pow(-x, n + 1);\nconst b = Math.pow(a, 2).toFixed();\n",
    );
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const a = (-x) ** (n + 1);\nconst b = (a ** 2).toFixed();\n");
}

#[test]
fn substr_call() {
    example(
        "substr-call",
        r#"
export const a = "hello".substr(1, 3); // want "`substr` is a legacy method"
export const b = "hello".substring(1, 3);
"#,
    );
}

#[test]
fn node_builtin_without_protocol() {
    example(
        "node-builtin-without-protocol",
        r#"
import fs from "fs"; // want "`fs` is built in"
import path from "node:path";
import lodash from "lodash";
const cp = require("child_process"); // want "`child_process` is built in"
export { readFile } from "fs/promises"; // want "`fs/promises` is built in"
export const all = [fs, path, lodash, cp];
"#,
    );
}

#[test]
fn for_as_while() {
    example(
        "for-as-while",
        r#"
export function drain(queue: number[]) {
  for (; queue.length > 0; ) { // want "this `for` has only a condition"
    queue.pop();
  }
  for (;;) {
    break;
  }
  for (let i = 0; i < 3; ) {
    i++;
  }
}
"#,
    );
    let (out, applicabilities) = fixes::fixed("for-as-while", "for (; ok(); ) {}\n");
    assert_eq!((out.as_str(), applicabilities), ("while (ok()) {}\n", vec![Unsafe]));
}

/// The fix of `name` on `before`, which must give `after` with one fix of `applicability`.
fn fixes_to(name: &str, before: &str, after: &str, applicability: Applicability) {
    assert_eq!(fixes::fixed(name, before), (after.to_owned(), vec![applicability]), "{name}");
}

#[test]
fn apply_for_spread_fix() {
    fixes_to("apply-for-spread", "fn.apply(null, args);\n", "fn(...args);\n", Unsafe);
}

#[test]
fn global_number_function_fix() {
    let before = "export const a = parseInt(s, 10);\n";
    fixes_to("global-number-function", before, "export const a = Number.parseInt(s, 10);\n", Unsafe);
}

#[test]
fn has_own_property_call_fix() {
    let before = "export const a = Object.prototype.hasOwnProperty.call(o, k);\n";
    fixes_to("has-own-property-call", before, "export const a = Object.hasOwn(o, k);\n", Unsafe);
}

#[test]
fn node_builtin_without_protocol_fix() {
    let before = "import fs from \"fs\";\n";
    fixes_to("node-builtin-without-protocol", before, "import fs from \"node:fs\";\n", Unsafe);
}

#[test]
fn object_shorthand_fix() {
    fixes_to(
        "object-shorthand",
        "export const a = { name: name };\n",
        "export const a = { name };\n",
        Unsafe,
    );
}

#[test]
fn trim_left_right_fix() {
    fixes_to(
        "trim-left-right",
        "export const a = s.trimLeft();\n",
        "export const a = s.trimStart();\n",
        Unsafe,
    );
}
