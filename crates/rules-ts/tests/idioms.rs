mod common;

use common::example;

#[test]
fn body_left_empty() {
    example(
        "body-left-empty",
        r#"
export function reset() {} // want "has an empty body"
export function noop() {
  // Intentionally left empty: the default handler does nothing.
}
"#,
    );
}

#[test]
fn unused_trailing_parameter() {
    example(
        "unused-trailing-parameter",
        r#"
export function greet(name: string, punctuation: string) { // want "the parameter `punctuation` is never used"
  return `Hello ${name}`;
}
"#,
    );
}

#[test]
fn var_read_before_declared() {
    example(
        "var-read-before-declared",
        r#"
export function total() {
  const first = sum; // want "`sum` is read before its `var` declaration"
  var sum = 1;
  return first + sum;
}
"#,
    );
}

#[test]
fn prefix_test_by_hand() {
    example(
        "prefix-test-by-hand",
        r#"
export const hidden = (name: string) => name.indexOf(".") === 0; // want "this tests for a prefix"
export const fine = (name: string) => name.startsWith(".");
"#,
    );
}

#[test]
fn constructor_starts_async_work() {
    example(
        "constructor-starts-async-work",
        r#"
export class Store {
  data: unknown = null;
  constructor(private url: string) {
    this.load(); // want "this constructor starts asynchronous work"
  }
  async load() {
    this.data = await fetch(this.url);
  }
}
"#,
    );
}

#[test]
fn whole_object_fallback_argument() {
    example(
        "whole-object-fallback-argument",
        r#"
export function connect(options = { retries: 3, timeout: 10 }) { // want "a partial object passed by a caller replaces all of these defaults"
  return options;
}
"#,
    );
}

#[test]
fn length_guard_before_some() {
    example(
        "length-guard-before-some",
        r#"
export const anyNegative = (values: number[]) => values.length > 0 && values.some((v) => v < 0); // want "`some` gives `false` for an empty array"
"#,
    );
}

#[test]
fn manual_array_flatten() {
    example(
        "manual-array-flatten",
        r#"
export const all = (lists: number[][]) => [].concat(...lists); // want "this flattens an array by hand"
"#,
    );
}

#[test]
fn find_index_of_value() {
    example(
        "find-index-of-value",
        r#"
export const position = (ids: string[], id: string) => ids.findIndex((x) => x === id); // want "this searches for one value, which `indexOf` does"
"#,
    );
}

#[test]
fn index_from_length() {
    example(
        "index-from-length",
        r#"
export const last = (items: string[]) => items[items.length - 1]; // want "this reads from the end of the array"
"#,
    );
}

#[test]
fn code_unit_string_method() {
    example(
        "code-unit-string-method",
        r#"
export const code = (s: string) => s.charCodeAt(0); // want "this works on UTF-16 code units"
export const char = (n: number) => String.fromCharCode(n); // want "this works on UTF-16 code units"

// Code units are what a lexer compares with ASCII codes.
export function isLineEnd(s: string, i: number) {
  if (s.charCodeAt(i) === 13 || (s.charCodeAt(i)) === 10) {
    return true;
  }
  switch (s.charCodeAt(i + 1)) {
    case 61:
      return true;
  }
  return s.charCodeAt(i) - "a".charCodeAt(0) < 26 && String.fromCharCode(65, 66) !== "";
}
"#,
    );
}

#[test]
fn parameter_defaulted_in_body() {
    example(
        "parameter-defaulted-in-body",
        r#"
export function retry(times?: number) {
  times = times || 3; // want "this fallback belongs in the signature"
  return times;
}
"#,
    );
}

#[test]
fn conversion_wrapped_in_arrow() {
    example(
        "conversion-wrapped-in-arrow",
        r#"
export const numbers = (values: string[]) => values.map((v) => Number(v)); // want "this arrow only calls `Number`"
"#,
    );
}

#[test]
fn method_taken_from_literal() {
    example(
        "method-taken-from-literal",
        r#"
export function list(args: ArrayLike<number>) {
  return [].slice.call(args); // want "`slice` is taken from a new literal"
}
"#,
    );
}

#[test]
fn doubled_backslashes_in_string() {
    example(
        "doubled-backslashes-in-string",
        r#"
export const path = "C:\\Users\\app\\config"; // want "these doubled backslashes read better"
export const plain = "C:/Users/app";
"#,
    );
}

#[test]
fn type_guard_throws_plain_error() {
    example(
        "type-guard-throws-plain-error",
        r#"
export function name(value: unknown) {
  if (typeof value !== "string") throw new Error("expected a string"); // want "this follows a type check"
  return value;
}
"#,
    );
}

#[test]
fn property_copied_to_same_name() {
    example(
        "property-copied-to-same-name",
        r#"
export function show(user: { name: string }) {
  const name = user.name; // want "this copies a property to a variable of the same name"
  return name;
}
"#,
    );
}

#[test]
fn uses_ternary() {
    example(
        "uses-ternary",
        r#"
export const sign = (n: number) => n < 0 ? -1 : 1; // want "this value is chosen with `?:`"
"#,
    );
}

#[test]
fn boolean_flag_picks_branch() {
    example(
        "boolean-flag-picks-branch",
        r#"
export function render(text: string, bold: boolean) { // want "`bold` only selects one of two branches"
  if (bold) {
    return `<b>${text}</b>`;
  } else {
    return text;
  }
}
"#,
    );
}

#[test]
fn var_escapes_block() {
    example(
        "var-escapes-block",
        r#"
export function pick(ok: boolean) {
  if (ok) {
    var label = "yes";
  }
  return label; // want "`label` is declared inside a block and used outside it"
}
"#,
    );
}

#[test]
fn invisible_line_end_spaces() {
    example(
        "invisible-line-end-spaces",
        r"
export const a = 1;
export const b = 2;
",
    );
}

#[test]
fn tab_indentation() {
    example(
        "tab-indentation",
        r#"
export function f() {
	return 1; // want "this line is indented with tabs"
}
"#,
    );
}

#[test]
fn no_newline_at_end() {
    example(
        "no-newline-at-end",
        r"
export const a = 1;
",
    );
}

#[test]
fn crowded_line() {
    example(
        "crowded-line",
        r#"
export function swap(a: number[]) {
  const t = a[0]; a[0] = a[1]; // want "this statement is on the same line as the one before"
  a[1] = t;
}
"#,
    );
}

#[test]
fn comment_after_code() {
    example(
        "comment-after-code",
        r"
export const retries = 3;
",
    );
}

#[test]
fn asi_dependent_statement() {
    example(
        "asi-dependent-statement",
        r#"
export const a = 1 // want "this statement has no semicolon"
export const b = 2;
"#,
    );
}
