//! Style rules about expressions and statements written the long way round.

mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability;
use tx0_diagnostics::Applicability::Unsafe;

#[test]
fn else_after_return() {
    example(
        "else-after-return",
        r#"
export function sign(n: number) {
  if (n < 0) {
    return -1;
  } else { // want "this `else` only adds nesting"
    console.log(n);
  }
  if (n > 0) {
    console.log(n);
  } else {
    return 0;
  }
  if (n === 1) {
    return 1;
  } else if (n === 2) {
    return 2;
  }
  return 3;
}
"#,
    );
}

#[test]
fn quoted_member_access() {
    example(
        "quoted-member-access",
        r#"
export function read(user: Record<string, string>) {
  const a = user["name"]; // want "can be written `.name`"
  const b = user["first-name"];
  const c = user?.["id"]; // want "can be written `.id`"
  return [a, b, c];
}
"#,
    );
    let (out, applicabilities) = fixes::fixed("quoted-member-access", "a['b'];\nc?.['d'];\n");
    assert_eq!((out.as_str(), applicabilities), ("a.b;\nc?.d;\n", vec![Unsafe, Unsafe]));
}

#[test]
fn compound_assignment_candidate() {
    example(
        "compound-assignment-candidate",
        r#"
export function sum(items: number[]) {
  let total = 0;
  for (const item of items) {
    total = total + item; // want "can be written with `+=`"
  }
  total = item2 - total;
  total = total * 2 + 1;
  return total;
}
declare const item2: number;
"#,
    );
    let (out, applicabilities) = fixes::fixed("compound-assignment-candidate", "x = x + a * b;\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "x += a * b;\n");
}

#[test]
fn chained_assignment() {
    example(
        "chained-assignment",
        r#"
export function reset() {
  let a, b;
  a = b = 0; // want "assigns more than one variable"
  const c = (b = 1); // want "assigns more than one variable"
  return [a, b, c];
}
"#,
    );
}

#[test]
fn reversed_equality_operands() {
    example(
        "reversed-equality-operands",
        r#"
export function isAdmin(role: string) {
  return "admin" === role || role === "root"; // want "the literal comes first"
}

export function isRoot(role: string) {
  return role === "root";
}
"#,
    );
    let (out, applicabilities) = fixes::fixed("reversed-equality-operands", "if (1 == x) {}\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "if (x == 1) {}\n");
}

#[test]
fn missing_braces() {
    example(
        "missing-braces",
        r#"
export function f(items: number[]) {
  if (items.length) return 1; // want "this body has no braces"
  for (const x of items) console.log(x); // want "this body has no braces"
  if (items.length > 1) {
    return 2;
  } else if (items.length > 2) {
    return 3;
  }
  return 0;
}
"#,
    );
}

#[test]
fn backtick_string_without_placeholder() {
    example(
        "backtick-string-without-placeholder",
        r#"
export const a = `ready`; // want "has no substitution"
export const b = `count: ${a}`;
export const c = `it's`;
export const d = String.raw`x`;
"#,
    );
    let (out, applicabilities) = fixes::fixed("backtick-string-without-placeholder", "const a = `x`;\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const a = \"x\";\n");
}

#[test]
fn optional_chain_candidate() {
    example(
        "optional-chain-candidate",
        r#"
export function name(user?: { profile?: { name: string } }) {
  const a = user && user.profile; // want "`?.` says the same"
  const b = user && user.profile && user.profile.name; // want "`?.` says the same"
  const c = user && other.profile;
  return [a, b, c];
}
declare const other: { profile: string };
"#,
    );
}

#[test]
fn index_of_existence() {
    example(
        "index-of-existence",
        r#"
export function has(list: string[], item: string) {
  const a = list.indexOf(item) !== -1; // want "`includes` asks directly"
  const b = list.indexOf(item) >= 0; // want "`includes` asks directly"
  const c = list.indexOf(item) === 2;
  return [a, b, c];
}
"#,
    );
}

#[test]
fn filter_for_existence() {
    example(
        "filter-for-existence",
        r#"
export function any(items: number[]) {
  const a = items.filter((x) => x > 1).length > 0; // want "`some` stops at the first"
  const b = items.filter((x) => x > 1)[0]; // want "`find` stops there"
  const c = items.filter((x) => x > 1).length > 2;
  return [a, b, c];
}
"#,
    );
}

#[test]
fn console_call() {
    example(
        "console-call",
        r#"
export function run() {
  console.log("starting"); // want "`console.log` writes output directly"
  console.error("failed");
  logger.log("fine");
}
declare const logger: { log(s: string): void };
"#,
    );
}

#[test]
fn setter_without_getter() {
    example(
        "setter-without-getter",
        r#"
export const config = {
  set level(value: number) { // want "`level` has a setter but no getter"
    console.warn(value);
  },
  get mode() {
    return 1;
  },
  set mode(value: number) {
    console.warn(value);
  },
};
export class Store {
  static get size() {
    return 0;
  }
  set size(value: number) { // want "`size` has a setter but no getter"
    console.warn(value);
  }
}
"#,
    );
}

#[test]
fn method_without_this() {
    example(
        "method-without-this",
        r#"
export class Formatter {
  prefix = ">";
  format(text: string) {
    return this.prefix + text;
  }
  pad(text: string) { // want "`pad` never uses `this`"
    return " " + text;
  }
  later() {
    return () => this.prefix;
  }
  static make() {
    return new Formatter();
  }
}
"#,
    );
}

#[test]
fn promise_wrap_in_async() {
    example(
        "promise-wrap-in-async",
        r#"
export async function load(ok: boolean) {
  if (!ok) {
    return Promise.reject(new Error("no")); // want "throw the error"
  }
  return Promise.resolve(1); // want "return the value"
}
export function plain() {
  return Promise.resolve(2);
}
"#,
    );
}

#[test]
fn promise_all_single() {
    example(
        "promise-all-single",
        r#"
export async function load(a: Promise<number>, b: Promise<number>, list: Promise<number>[]) {
  const [x] = await Promise.all([a]); // want "holds a single promise"
  const y = await Promise.all([a, b]);
  const z = await Promise.all([...list]);
  return [x, y, z];
}
"#,
    );
}

#[test]
fn json_deep_clone() {
    example(
        "json-deep-clone",
        r#"
export function copy<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)); // want "use `structuredClone`"
}
export function parse(text: string) {
  return JSON.parse(text);
}
"#,
    );
}

#[test]
fn min_max_ternary() {
    example(
        "min-max-ternary",
        r#"
export function bounds(a: number, b: number) {
  const low = a < b ? a : b; // want "picks the smaller of two values"
  const high = a < b ? b : a; // want "picks the larger of two values"
  const other = a < b ? 1 : 2;
  return [low, high, other];
}
"#,
    );
}

#[test]
fn environment_specific_global() {
    example(
        "environment-specific-global",
        r#"
export function schedule(fn: () => void) {
  window.setTimeout(fn, 10); // want "`globalThis` names it in all"
  const href = window.location.href;
  return href;
}
"#,
    );
}

#[test]
fn typeof_on_declared_name() {
    example(
        "typeof-on-declared-name",
        r#"
export function check(value: unknown, options: { name?: string }) {
  const a = typeof value === "undefined"; // want "compare it with `undefined` directly"
  const b = typeof options.name !== "undefined"; // want "compare it with `undefined` directly"
  const c = typeof someGlobal === "undefined";
  return [a, b, c];
}
"#,
    );
}
