//! Conventions of names, comments and module structure, and repeated code.

mod common;

use common::{example, rule};
use tx0_config::{Effective, Level, ParamValue};
use tx0_diagnostics::suppress::Date;
use tx0_rule::check_file;
use tx0_ts::Dialect;
use tx0_ts_rules::pack_with;

/// The messages of a rule's findings with one parameter set.
fn with_param(name: &str, param: &str, value: ParamValue, path: &str, text: &str) -> Vec<String> {
    let rule = rule(name);
    let info = rule.info();
    let mut params: std::collections::BTreeMap<String, ParamValue> =
        info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect();
    params.insert(param.into(), value);
    let effective = Effective { rule: info.id.clone(), level: Level::Warning, params, because: Vec::new() };
    let pack = pack_with(Dialect::TYPESCRIPT, Vec::new());
    let report =
        check_file(&pack, &[(rule.as_ref(), &effective)], path, text, Date { year: 2026, month: 1, day: 1 });
    report.findings.into_iter().map(|f| f.message).collect()
}

#[test]
fn class_naming() {
    example(
        "class-naming",
        r#"
export class userStore {} // want "the type name `userStore` is not written in PascalCase"
export interface Point {
  x: number;
}
export type point_list = Point[]; // want "the type name `point_list` is not written in PascalCase"
export enum Color {
  Red,
}
class _Internal {}
export const used = _Internal;
"#,
    );
    let text = "class user_store {}\nclass UserStore {}\n";
    assert_eq!(
        with_param("class-naming", "style", ParamValue::String("snake_case".into()), "a.ts", text).len(),
        1
    );
}

#[test]
fn function_naming() {
    example(
        "function-naming",
        r#"
export function load_user() { // want "the function name `load_user` is not written in camelCase or PascalCase"
  return 1;
}
export function Component() {
  return 2;
}
export class Service {
  fetch_all() { // want "the function name `fetch_all` is not written"
    return 3;
  }
  "quoted-name"() {
    return 4;
  }
}
"#,
    );
}

#[test]
fn variable_naming() {
    example(
        "variable-naming",
        r#"
const MAX_SIZE = 10;
export function area(side_length: number) { // want "the variable name `side_length` is not written"
  const { user_id } = { user_id: 1 };
  const Result = side_length * side_length;
  let total_value = Result + user_id + MAX_SIZE; // want "the variable name `total_value` is not written"
  return total_value;
}
"#,
    );
}

#[test]
fn todo_comment() {
    example(
        "todo-comment",
        r#"
export function f() {
  // TODO: handle errors // want "marks unfinished work"
  /* FIXME later */ return 1; // want "marks unfinished work"
}
// The method todos() returns items.
"#,
    );
}

#[test]
fn blanket_lint_disable() {
    example(
        "blanket-lint-disable",
        r#"
/* eslint-disable */ // want "turns off every rule"
// eslint-disable-next-line no-console
console.log(1);
console.log(2); // eslint-disable-line -- noisy // want "turns off every rule"
"#,
    );
}

#[test]
fn disabled_code_comment() {
    example(
        "disabled-code-comment",
        r#"
export function f(items: number[]) {
  // const old = items.map((x) => x * 2); // want "holds code that was switched off"
  // console.log(old); // want "holds code that was switched off"
  // This explains why the list is sorted.
  return items.sort();
}
"#,
    );
}

#[test]
fn triple_slash_reference() {
    example(
        "triple-slash-reference",
        r#"
/// <reference path="./globals.ts" /> // want "this reference includes a file"
/// <reference types="node" />
export const x = 1;
"#,
    );
    assert!(
        with_param(
            "triple-slash-reference",
            "x",
            ParamValue::Integer(0),
            "a.d.ts",
            "/// <reference path=\"./b.d.ts\" />\n"
        )
        .is_empty()
    );
}

#[test]
fn namespace_declaration() {
    example(
        "namespace-declaration",
        r#"
export namespace Geometry { // want "this namespace groups code"
  export const unit = 1;
  export namespace Inner {
    export const two = 2;
  }
}
declare namespace Ambient {
  const x: number;
}
declare global {
  interface Window {
    flag: boolean;
  }
}
"#,
    );
}

#[test]
fn require_in_module() {
    example(
        "require-in-module",
        r#"
import path from "path";
const fs = require("fs"); // want "`require` in an ES module"
export const both = [path, fs];
"#,
    );
    example("require-in-module", "const fs = require(\"fs\");\nmodule.exports = fs;\n");
}

#[test]
fn duplicate_string() {
    example(
        "duplicate-string",
        r#"
export function events(on: (name: string) => void) {
  on("user-signed-in"); // want "this string is written 3 times"
  on("user-signed-in");
  on("user-signed-in");
  on("short");
  on("short");
  on("short");
}
"#,
    );
}

#[test]
fn identical_function_bodies() {
    example(
        "identical-function-bodies",
        r#"
export function first(items: number[]) {
  const sorted = items.slice();
  sorted.sort();
  return sorted;
}
export function second(items: number[]) { // want "this body repeats the one of `first`"
  const sorted = items.slice();
  sorted.sort();
  return sorted;
}
export function short(items: number[]) {
  return items;
}
export function shorter(items: number[]) {
  return items;
}
"#,
    );
}

#[test]
fn concat_instead_of_template() {
    example(
        "concat-instead-of-template",
        r#"
export function greet(name: string, count: number) {
  const a = "Hello " + name + ", you have " + count + " messages"; // want "joins strings and values"
  const b = "a" + "b";
  const c = count + 1;
  return [a, b, c];
}
"#,
    );
}

#[test]
fn blocking_dialog() {
    example(
        "blocking-dialog",
        r#"
export function ask() {
  alert("Saved"); // want "`alert` blocks the page"
  const sure = window.confirm("Sure?"); // want "`confirm` blocks the page"
  return sure && dialog.prompt("x");
}
declare const dialog: { prompt(s: string): boolean };
"#,
    );
}

#[test]
fn hardcoded_ip_address() {
    example(
        "hardcoded-ip-address",
        r#"
export const server = "10.20.30.40"; // want "is the address of a particular machine"
export const withPort = "172.16.0.5:8080"; // want "is the address of a particular machine"
export const local = "127.0.0.1";
export const docs = "192.0.2.10";
export const version = "1.2.3";
export const notIp = "300.1.1.1";
"#,
    );
}
