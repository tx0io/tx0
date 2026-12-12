mod common;

use common::example;

#[test]
fn label_in_switch() {
    example(
        "label-in-switch",
        r#"
export function kind(n: number) {
  switch (n) {
    case 1:
      return "one";
    two: // want "this label in a `case` is not a case"
      return "two";
  }
  return "";
}
"#,
    );
}

#[test]
fn labeled_statement() {
    example(
        "labeled-statement",
        r#"
export function find(rows: number[][]) {
  outer: for (const row of rows) { // want "this label is a target for jumps"
    for (const cell of row) {
      if (cell < 0) break outer;
    }
  }
}
"#,
    );
}

#[test]
fn float_equality() {
    example(
        "float-equality",
        r#"
export const close = (a: number, b: number) => a + b === 0.3; // want "this compares a floating point value"
export const whole = (a: number) => a === 3;
"#,
    );
}

#[test]
fn block_scoped_function_declaration() {
    example(
        "block-scoped-function-declaration",
        r#"
export function setup(debug: boolean) {
  if (debug) {
    function log() {} // want "this function is declared in a block"
    log();
  }
}
"#,
    );
}

#[test]
fn unfiltered_for_in() {
    example(
        "unfiltered-for-in",
        r#"
export function copy(from: Record<string, number>, to: Record<string, number>) {
  for (const key in from) to[key] = from[key]; // want "this loop also visits inherited properties"
  for (const key in from) {
    if (Object.hasOwn(from, key)) to[key] = from[key];
  }
}
"#,
    );
}

#[test]
fn empty_class() {
    example(
        "empty-class",
        r#"
export class Marker {} // want "this class has no members"
export class Base extends Error {}
"#,
    );
}

#[test]
fn explicit_undefined_store() {
    example(
        "explicit-undefined-store",
        r#"
export function reset(state: { user?: string }) {
  state.user = undefined; // want "this assigns `undefined` explicitly"
  delete state.user;
}
"#,
    );
}

#[test]
fn namespace_import() {
    example(
        "namespace-import",
        r#"
import * as utils from "./utils"; // want "this imports everything `./utils` exports"
import { pick } from "./utils";
export const both = [utils, pick];
"#,
    );
}

#[test]
fn swapped_arguments() {
    example(
        "swapped-arguments",
        r#"
function move(from: string, to: string) {
  return `${from}->${to}`;
}
export function back(from: string, to: string) {
  return move(to, from); // want "`to` and `from` are passed in the opposite order"
}
"#,
    );
}

#[test]
fn misleading_indentation() {
    example(
        "misleading-indentation",
        r#"
export function check(ok: boolean, log: (s: string) => void) {
  if (!ok)
    log("failed");
    log("done"); // want "this statement is indented like the body above"
}
"#,
    );
}

#[test]
fn if_after_closing_brace() {
    example(
        "if-after-closing-brace",
        r#"
export function sign(n: number) {
  let s = 0;
  if (n > 0) {
    s = 1;
  } if (n < 0) { // want "this `if` starts on the line where the previous block ends"
    s = -1;
  }
  return s;
}
"#,
    );
}

#[test]
fn unindented_conditional_body() {
    example(
        "unindented-conditional-body",
        r#"
export function warn(bad: boolean, log: () => void) {
  if (bad)
  log(); // want "this body is not indented"
}
"#,
    );
}

#[test]
fn delete_leaves_array_hole() {
    example(
        "delete-leaves-array-hole",
        r#"
export function drop(i: number) {
  const items = [1, 2, 3];
  delete items[i]; // want "`delete` leaves a hole in the array"
  return items;
}
"#,
    );
}

#[test]
fn top_level_this() {
    example(
        "top-level-this",
        r#"
export const root = this; // want "`this` is `undefined` at the top level of a module"
export class A {
  self = this;
}
"#,
    );
}

#[test]
fn every_return_same_literal() {
    example(
        "every-return-same-literal",
        r#"
export function save(ok: boolean, log: () => void) { // want "returns the same value on every path"
  if (!ok) {
    log();
    return true;
  }
  return true;
}
"#,
    );
}

#[test]
fn arrow_block_with_only_return() {
    example(
        "arrow-block-with-only-return",
        r#"
export const double = (x: number) => { return x * 2; }; // want "this block only returns a value"
export const triple = (x: number) => x * 3;
"#,
    );
}

#[test]
fn prototype_method_assignment() {
    example(
        "prototype-method-assignment",
        r#"
function Counter(this: { n: number }) {
  this.n = 0;
}
Counter.prototype.inc = function () { // want "this method is added to a prototype by hand"
  this.n++;
};
"#,
    );
}

#[test]
fn named_index_on_array() {
    example(
        "named-index-on-array",
        r#"
export function totals() {
  const rows = [1, 2];
  rows["sum"] = 3; // want "`sum` is a named property of an array"
  return rows;
}
"#,
    );
}

#[test]
fn constructor_called_both_ways() {
    example(
        "constructor-called-both-ways",
        r#"
function Point(this: { x: number }, x: number) {
  this.x = x;
}
export const a = new Point(1);
export const c = Point.call({ x: 0 }, 3);
export function d() {
  return Point(4); // want "`Point` is called with `new` elsewhere, but not here"
}
"#,
    );
}

#[test]
fn void_discards_value() {
    example(
        "void-discards-value",
        r#"
export function start(run: () => Promise<void>) {
  void run();
  const later = () => void run();
  const value = void run(); // want "`void` discards this value"
  return [void 0, later, value];
}
"#,
    );
}

#[test]
fn arithmetic_on_non_number() {
    example(
        "arithmetic-on-non-number",
        r#"
export const half = (n: number) => n / "two"; // want "this arithmetic has an operand that converts to `NaN`"
export const fine = (n: number) => n / 2;
"#,
    );
}

#[test]
fn comparison_with_non_number() {
    example(
        "comparison-with-non-number",
        r#"
export const later = (n: number) => n > undefined; // want "this comparison has an operand that is not a number"
export const fine = (n: number) => n > 0;
"#,
    );
}

#[test]
fn math_call_with_array() {
    example(
        "math-call-with-array",
        r#"
export function top() {
  const scores = [3, 9, 4];
  return Math.max(scores); // want "this passes an array where separate numbers are expected"
}
export const best = Math.max(...[3, 9, 4]);
export function typed(xs: number[], ys: readonly number[], zs: Array<number>, n: number, keys: keyof number[]) {
  const low: ReadonlyArray<number> = ys;
  return [
    Math.max(xs), // want "this passes an array where separate numbers are expected"
    Math.min(ys), // want "this passes an array"
    Math.max(zs), // want "this passes an array"
    Math.min(low), // want "this passes an array"
    Math.max(...xs),
    Math.max(n),
    Math.max(xs, n),
    Math.max(keys),
  ];
}
"#,
    );
}

#[test]
fn inconsistent_return() {
    example(
        "inconsistent-return",
        r#"
export function find(items: string[], key: string) {
  for (const item of items) {
    if (item === key) return item;
  }
  return; // want "this returns nothing while other paths"
}
"#,
    );
}

#[test]
fn write_only_collection() {
    example(
        "write-only-collection",
        r#"
export function collect(items: number[]) {
  const seen = new Set(); // want "`seen` is filled but never read"
  for (const item of items) seen.add(item);
  return items.length;
}
"#,
    );
}

#[test]
fn mutating_method_result_assigned() {
    example(
        "mutating-method-result-assigned",
        r#"
export function ranked(scores: number[]) {
  const sorted = scores.sort((a, b) => b - a); // want "`sort` changes this array in place"
  const copy = [...scores].sort((a, b) => b - a);
  return [sorted, copy];
}
"#,
    );
}

#[test]
fn for_in_over_array() {
    example(
        "for-in-over-array",
        r#"
export function sum() {
  const values = [1, 2, 3];
  let total = 0;
  for (const i in values) total += Number(i); // want "`for...in` gives the indexes of this array"
  return total;
}
"#,
    );
}

#[test]
fn overwritten_element() {
    example(
        "overwritten-element",
        r#"
export function fill(m: Map<string, number>, a: number[]) {
  m.set("a", 1);
  m.set("a", 2); // want "this overwrites the value set by the statement before"
  a[0] = 1;
  a[1] = 2;
}
"#,
    );
}

#[test]
fn read_of_empty_collection() {
    example(
        "read-of-empty-collection",
        r#"
export function names() {
  const users: string[] = [];
  return users.map((u) => u.toUpperCase()); // want "`users` is always empty here"
}
"#,
    );
}

#[test]
fn increment_inside_expression() {
    example(
        "increment-inside-expression",
        r#"
export function copy(from: number[], to: number[]) {
  let i = 0;
  while (i < from.length) to[i] = from[i++]; // want "this increment is part of a larger expression"
  i++;
}
"#,
    );
}

#[test]
fn for_loop_equality_test() {
    example(
        "for-loop-equality-test",
        r#"
export function evens(n: number, out: number[]) {
  for (let i = 0; i !== n; i += 2) out.push(i); // want "this loop steps by more than one"
  for (let i = 0; i < n; i += 2) out.push(i);
}
"#,
    );
}

#[test]
fn continue_statement() {
    example(
        "continue-statement",
        r#"
export function positives(values: number[], out: number[]) {
  for (const v of values) {
    if (v <= 0) continue; // want "`continue` skips the rest of this iteration"
    out.push(v);
  }
}
"#,
    );
}

#[test]
fn loop_with_several_exits() {
    example(
        "loop-with-several-exits",
        r#"
export function first(values: number[]) {
  let found = -1;
  for (const v of values) { // want "this loop has 2 `break` and `continue` statements"
    if (v < 0) continue;
    if (v > 10) break;
    found = v;
  }
  return found;
}
"#,
    );
}

#[test]
fn doubled_parentheses() {
    example(
        "doubled-parentheses",
        r#"
export const total = (a: number, b: number) => ((a + b)) * 2; // want "these parentheses are inside another pair"
export const sum = (a: number, b: number) => (a + b) * 2;
"#,
    );
}

#[test]
fn builtin_constructed_by_call() {
    example(
        "builtin-constructed-by-call",
        r#"
export const cache = Map(); // want "`Map` can only be constructed with `new`"
export const fine = new Map();
"#,
    );
}

#[test]
fn parse_int_as_callback() {
    example(
        "parse-int-as-callback",
        r#"
export const numbers = ["1", "2", "3"].map(parseInt); // want "this callback receives the index as its radix"
export const fine = ["1", "2", "3"].map(Number);
"#,
    );
}

#[test]
fn this_argument_ignored_by_arrow() {
    example(
        "this-argument-ignored-by-arrow",
        r#"
export class List {
  items = [1, 2];
  factor = 2;
  scaled() {
    return this.items.map((n) => n * this.factor, this); // want "an arrow callback ignores this `this` argument"
  }
}
"#,
    );
}

#[test]
fn realm_sensitive_instanceof() {
    example(
        "realm-sensitive-instanceof",
        r#"
export const list = (x: unknown) => x instanceof Array; // want "`Array.isArray` also recognizes arrays"
export const text = (x: unknown) => typeof x === "string";
"#,
    );
}

#[test]
fn thenable_object() {
    example(
        "thenable-object",
        r#"
export const task = {
  then(next: () => void) { // want "a `then` member makes this object look like a promise"
    next();
  },
};
"#,
    );
}

#[test]
fn error_without_message() {
    example(
        "error-without-message",
        r#"
export function fail(): never {
  throw new Error(); // want "this `Error` has no message"
}
"#,
    );
}

#[test]
fn date_clone_through_timestamp() {
    example(
        "date-clone-through-timestamp",
        r#"
export const copy = (d: Date) => new Date(d.getTime()); // want "`new Date(date)` copies a date"
export const fine = (d: Date) => new Date(d);
"#,
    );
}

#[test]
fn spread_fallback_object() {
    example(
        "spread-fallback-object",
        r#"
export const merged = (o?: object) => ({ a: 1, ...(o || {}) }); // want "spreading `null` or `undefined` adds nothing"
export const plain = (o?: object) => ({ a: 1, ...o });
"#,
    );
}

#[test]
fn needless_spread() {
    example(
        "needless-spread",
        r#"
export const all = [...[1, 2], 3]; // want "this literal is spread where its elements could be written directly"
export const copy = (a: number[]) => [...a, 3];
"#,
    );
}

#[test]
fn number_literal_trailing_zeros() {
    example(
        "number-literal-trailing-zeros",
        r#"
export const scale = 1.0; // want "`1.0` has digits after the point that change nothing"
export const half = 0.5;
"#,
    );
}

#[test]
fn bitwise_truncation() {
    example(
        "bitwise-truncation",
        r#"
export const whole = (n: number) => ~~n; // want "`~~` truncates to 32 bits"
export const also = (n: number) => n | 0; // want "`| 0` truncates to 32 bits"
"#,
    );
}

#[test]
fn consecutive_push_calls() {
    example(
        "consecutive-push-calls",
        r#"
export function build() {
  const out: number[] = [];
  out.push(1);
  out.push(2); // want "this `push` could be combined with the one before"
  return out;
}
"#,
    );
}
