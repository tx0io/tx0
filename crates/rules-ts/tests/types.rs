mod common;

use common::example;

#[test]
fn computed_enum_member() {
    example(
        "computed-enum-member",
        r#"
declare function nextId(): number;
export enum Code {
  Ok = 0,
  Next = nextId(), // want "this enum member is computed when the code runs"
  Flag = 1 << 2,
}
"#,
    );
}

#[test]
fn enum_mixes_explicit_and_implicit() {
    example(
        "enum-mixes-explicit-and-implicit",
        r#"
export enum Level { // want "some members of this enum have explicit values"
  Low,
  Mid = 5,
  High,
}
export enum Step {
  First = 1,
  Second,
}
"#,
    );
}

#[test]
fn mutable_public_static_field() {
    example(
        "mutable-public-static-field",
        r#"
export class Config {
  static retries = 3; // want "`retries` is a static field that any code can change"
  static readonly timeout = 1000;
  private static cache = new Map<string, string>();
}
"#,
    );
}

#[test]
fn readonly_candidate_field() {
    example(
        "readonly-candidate-field",
        r#"
export class Client {
  private url: string; // want "`url` is never changed after construction"
  private calls = 0;
  constructor(url: string) {
    this.url = url;
  }
  call() {
    this.calls++;
    return this.url;
  }
}
"#,
    );
}

#[test]
fn scattered_overloads() {
    example(
        "scattered-overloads",
        r#"
export interface Parser {
  parse(text: string): number;
  reset(): void;
  parse(text: string, radix: number): number; // want "this overload of `parse` is separated from the others"
}
"#,
    );
}

#[test]
fn degenerate_intersection() {
    example(
        "degenerate-intersection",
        r#"
export type Loose = { id: string } & any; // want "`any` in an intersection makes the whole type `any`"
export type Fine = { id: string } & { name: string };
"#,
    );
}

#[test]
fn wide_union_type() {
    example(
        "wide-union-type",
        r#"
export function format(value: string | number | boolean | bigint | symbol | null | undefined) { // want "this union has 7 members"
  return String(value);
}
"#,
    );
}

#[test]
fn trailing_undefined_argument() {
    example(
        "trailing-undefined-argument",
        r#"
declare function log(message: string, context?: object): void;
log("start", undefined); // want "passing `undefined` last is the same as leaving the argument out"
log("start");
// The `undefined` is meant: a sole argument, assertions, stored values.
declare const assert: { equal(a: unknown, b: unknown): void };
declare function createContext<T>(value: T): T;
declare const map: Map<string, unknown>;
createContext<string | undefined>(undefined);
assert.equal(log("x"), undefined);
map.set("k", undefined);
"#,
    );
}

#[test]
fn three_state_flag_parameter() {
    example(
        "three-state-flag-parameter",
        r#"
export function render(text: string, bold?: boolean) { // want "this optional boolean can also be `undefined`"
  return bold ? `**${text}**` : text;
}
"#,
    );
}

#[test]
fn alias_of_single_type() {
    example(
        "alias-of-single-type",
        r#"
export type UserId = string; // want "this alias only renames `string`"
export type Pair = [string, string];
"#,
    );
}

#[test]
fn redundant_union_member() {
    example(
        "redundant-union-member",
        r#"
export type Width = number | "auto" | string; // want "this literal adds nothing next to `string`"
export type Size = "s" | "m" | "l";
"#,
    );
}

#[test]
fn literal_asserted_as_itself() {
    example(
        "literal-asserted-as-itself",
        r#"
export const side = "left" as "left"; // want "this literal is asserted to its own type"
export const other = "left" as const;
"#,
    );
}

#[test]
fn interface_with_only_call_signature() {
    example(
        "interface-with-only-call-signature",
        r#"
export interface Handler { // want "this interface only describes a function"
  (event: string): void;
}
export interface Named {
  (event: string): void;
  label: string;
}
"#,
    );
}

#[test]
fn fluent_method_names_class() {
    example(
        "fluent-method-names-class",
        r#"
export class Query {
  private parts: string[] = [];
  where(part: string): Query { // want "this method returns `this`"
    this.parts.push(part);
    return this;
  }
}
"#,
    );
}

#[test]
fn nullish_ternary() {
    example(
        "nullish-ternary",
        r#"
export const name = (n: string | null) => n !== null ? n : "anonymous"; // want "this picks a fallback for `null` or `undefined`"
export const fine = (n: string | null) => n ?? "anonymous";
"#,
    );
}
