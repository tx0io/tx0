//! Rules about declarations, their names and scopes, and about imports and exports.

mod common;

use common::{example, rule};
use tx0_rule::testing::run;
use tx0_ts::Dialect;
use tx0_ts_rules::pack_with;

#[test]
fn parameter_reassigned() {
    example(
        "parameter-reassigned",
        r#"
export function scale(value: number, factor: number) {
  value = value * factor; // want "the parameter `value` is assigned a new value"
  factor++; // want "the parameter `factor` is assigned a new value"
  const local = value;
  return local;
}
"#,
    );
}

#[test]
fn restricted_name_shadowed() {
    example(
        "restricted-name-shadowed",
        r#"
export function wrap(undefined: unknown) { // want "hides the global `undefined`"
  const NaN = 1; // want "hides the global `NaN`"
  type eval = string;
  return [undefined, NaN];
}
"#,
    );
}

#[test]
fn var_redeclared() {
    example(
        "var-redeclared",
        r#"
export function loops(items: number[]) {
  for (var i = 0; i < items.length; i++) {}
  for (var i = 0; i < 3; i++) {} // want "`i` is already declared with `var`"
  var total = 0;
  return total + i;
}
"#,
    );
}

#[test]
fn shadowed_variable() {
    example(
        "shadowed-variable",
        r#"
const limit = 10;
export function check(items: number[]) {
  const limit = 5; // want "`limit` hides a variable"
  return items.filter((item) => {
    const items = [item]; // want "`items` hides a variable"
    return items.length < limit;
  });
}
export function fresh(value: number) {
  return value;
}
"#,
    );
}

#[test]
fn exported_let() {
    example(
        "exported-let",
        r#"
export let counter = 0; // want "can be reassigned under its importers"
export const fixed = 1;
export var legacy = 2; // want "can be reassigned under its importers"
let local = 3;
export function bump() {
  counter += local;
}
"#,
    );
}

#[test]
fn default_parameter_before_required() {
    example(
        "default-parameter-before-required",
        r#"
export function greet(greeting = "Hello", name: string) { // want "only applies when `undefined` is passed"
  return greeting + name;
}
export function fine(name: string, greeting = "Hello", ...rest: string[]) {
  return greeting + name + rest.length;
}
export function optional(a = 1, b?: number) {
  return a + (b ?? 0);
}
"#,
    );
}

#[test]
fn duplicate_import() {
    example(
        "duplicate-import",
        r#"
import { readFile } from "fs";
import { writeFile } from "fs"; // want "`fs` is already imported above"
import type { Stats } from "fs";
import * as path from "path";
import { join } from "path";
import "./polyfills";
import "./polyfills";
export const used = [readFile, writeFile, path, join] as unknown as Stats;
"#,
    );
}

#[test]
fn self_import() {
    let pack = pack_with(Dialect::TYPESCRIPT, Vec::new());
    let rule = rule("self-import");
    let report = |path: &str, text: &str| {
        tx0_rule::check_file(
            &pack,
            &[(rule.as_ref(), &effective(rule.as_ref()))],
            path,
            text,
            tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 },
        )
        .findings
        .len()
    };
    let text = "import { a } from \"./widget\";\nexport { b } from \"./widget.js\";\nimport { c } from \"./other\";\n";
    assert_eq!(report("src/widget.ts", text), 2);
    assert_eq!(report("src/other.ts", text), 1);
    assert_eq!(report("src/index.ts", "export * from \"./index\";\n"), 0);
    // Types only load nothing: `import type`, and Flow's `import typeof`, which checks the
    // file's own exports.
    assert_eq!(report("src/widget.ts", "import type * as Self from \"./widget\";\n"), 0);
    let flow = pack_with(Dialect::FLOW, Vec::new());
    let typeof_self =
        "// @flow\nimport typeof * as Exports from \"./flags\";\nimport { a } from \"./flags\";\n";
    let findings = tx0_rule::check_file(
        &flow,
        &[(rule.as_ref(), &effective(rule.as_ref()))],
        "src/flags.js",
        typeof_self,
        tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 },
    )
    .findings;
    assert_eq!(findings.len(), 1, "{findings:?}");
    // From a JavaScript module, `./test.js` and `./test.cjs` are other files than `test.mjs`.
    let javascript = pack_with(Dialect::JAVASCRIPT, Vec::new());
    let mjs = "import a from \"./test.js\";\nimport \"./test.cjs\";\nimport b from \"./test.mjs\";\n";
    let findings = tx0_rule::check_file(
        &javascript,
        &[(rule.as_ref(), &effective(rule.as_ref()))],
        "lib/test.mjs",
        mjs,
        tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 },
    )
    .findings;
    assert_eq!(findings.len(), 1);
}

fn effective(rule: &dyn tx0_rule::Rule) -> tx0_config::Effective {
    let info = rule.info();
    tx0_config::Effective {
        rule: info.id.clone(),
        level: tx0_config::Level::Warning,
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    }
}

#[test]
fn empty_import_list() {
    example(
        "empty-import-list",
        r#"
import {} from "./setup"; // want "this import lists no names"
export {} from "./other"; // want "this re-export lists no names"
import "./polyfills";
export {};
"#,
    );
}

#[test]
fn new_on_lowercase_name() {
    example(
        "new-on-lowercase-name",
        r#"
declare function widget(): void;
declare class Widget {}
export const a = new widget(); // want "`widget` is called with `new`"
export const b = new Widget();
"#,
    );
}

#[test]
fn for_counter_changed_in_body() {
    example(
        "for-counter-changed-in-body",
        r#"
export function skip(items: string[]) {
  for (let i = 0; i < items.length; i++) {
    if (items[i] === "-") {
      i++; // want "`i` is stepped by the loop head and changed again"
    }
  }
  for (let j = 0; j < items.length; j += 2) {
    items.forEach(() => {
      j = 0;
    });
  }
  for (let k = 0; k < items.length; ) {
    k++;
  }
}
"#,
    );
}

#[test]
fn closure_over_loop_variable() {
    example(
        "closure-over-loop-variable",
        r#"
export function schedule(items: string[]) {
  for (var i = 0; i < items.length; i++) {
    setTimeout(() => console.log(i)); // want "sees `i` as the loop leaves it"
  }
  for (let j = 0; j < items.length; j++) {
    setTimeout(() => console.log(j));
  }
  for (var k = 0; k < items.length; k++) {
    items.forEach(() => console.log(k));
  }
  let index = 0;
  while (index < items.length) {
    setTimeout(() => console.log(index));
    index++;
  }
}
"#,
    );
}

#[test]
fn unread_private_member() {
    example(
        "unread-private-member",
        r#"
export class Store {
  private cache = new Map<string, number>();
  private stale = 0; // want "the private member `stale` is never used"
  #secret = 1; // want "the private member `#secret` is never used"
  constructor(private readonly name: string, private unused: number) {} // want "the private member `unused` is never used"
  get(key: string) {
    return this.cache.get(key) ?? this.name.length;
  }
  private helper() { // want "the private member `helper` is never used"
    return 1;
  }
}
"#,
    );
    let text = "class A {\n  private x = 1;\n  m() {\n    return this['x'];\n  }\n}\n";
    assert!(
        run(&pack_with(Dialect::TYPESCRIPT, Vec::new()), rule("unread-private-member").as_ref(), text)
            .findings
            .is_empty()
    );
}

#[test]
fn anonymous_default_export() {
    example(
        "anonymous-default-export",
        r#"
export default function () { // want "this default export has no name"
  return 1;
}
"#,
    );
    example(
        "anonymous-default-export",
        r#"
const value = 1;
export default () => value; // want "this default export has no name"
"#,
    );
    example("anonymous-default-export", "export default function named() {\n  return 1;\n}\n");
}

#[test]
fn self_import_example() {
    common::example_at(
        "self-import",
        "src/widget.ts",
        "import { a } from \"./widget\"; // want \"this module imports itself\"\nimport { c } from \"./other\";\nexport const d = a + c;\n",
    );
}
