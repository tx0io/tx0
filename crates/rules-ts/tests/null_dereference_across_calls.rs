mod common;

use common::example;

#[test]
fn results_of_functions_that_return_nothing() {
    example(
        "null-dereference-across-calls",
        r#"
interface User { id: string; name: string }

function find(users: User[], id: string): User | undefined {
  for (const u of users) {
    if (u.id === id) {
      return u;
    }
  }
  return undefined;
}

export function nameOf(users: User[], id: string) {
  return find(users, id).name; // want "`find(...)` can return `null` or `undefined`"
}

export function optional(users: User[], id: string) {
  return find(users, id)?.name;
}

export function checked(users: User[], id: string) {
  const u = find(users, id);
  if (!u) {
    throw new Error(id);
  }
  return u.name;
}

export function defaulted(users: User[], id: string) {
  const u = find(users, id) ?? { id, name: "" };
  return u.name;
}

export function guarded(users: User[], id: string) {
  const u = find(users, id);
  return u && u.name;
}

export function ternary(users: User[], id: string) {
  const u = find(users, id);
  return u !== undefined ? u.name : "";
}

export function asserted(users: User[], id: string) {
  return find(users, id)!.name;
}

export function title() {
  // The page's own elements: a lookup that finds nothing is a broken page, not a case to handle.
  return document.querySelector("h1").textContent;
}

export function stored() {
  return localStorage.getItem("theme").length; // want "`localStorage.getItem(...)` can return `null`"
}

export function storedChecked() {
  const v = localStorage.getItem("theme");
  return v ? v.length : 0;
}

export function version(text: string) {
  const m = /v(\d+)/.exec(text);
  return m[1]; // want "`RegExp.exec(...)` can return `null`"
}

function same(x: string | null) {
  if (x === null) {
    return x;
  }
  return x.trim();
}

export function passesThrough(text: string) {
  return same(text).length;
}
"#,
    );
}

#[test]
fn null_passed_to_a_parameter_that_is_used() {
    example(
        "null-dereference-across-calls",
        r#"
function size(text: string) {
  return text.trim().length;
}

export function caller() {
  return size(null); // want "`null` or `undefined` is passed to `size`"
}

function sizeOr(text?: string) {
  if (!text) {
    return 0;
  }
  return text.length;
}

export function callerSafe() {
  return sizeOr(undefined);
}
"#,
    );
}

#[test]
fn methods_through_this() {
    example(
        "null-dereference-across-calls",
        r#"
export class Cache {
  private items = new Map<string, string>();

  get(key: string) {
    if (this.items.has(key)) {
      return this.items.get(key);
    }
    return null;
  }

  upper(key: string) {
    return this.get(key).toUpperCase(); // want "`Cache.get(...)` can return `null`"
  }

  upperSafe(key: string) {
    return this.get(key)?.toUpperCase() ?? "";
  }
}
"#,
    );
}

#[test]
fn async_functions_conditions_and_try() {
    example(
        "null-dereference-across-calls",
        r#"
export class Store {
  async load(id: string): Promise<string | undefined> {
    if (id === "") {
      return undefined;
    }
    return id;
  }

  async save(id: string): Promise<void> {
    if (id === "") {
      return;
    }
  }

  async run(id: string) {
    this.save(id).catch(() => undefined);
    const value = await this.load(id);
    return value.length; // want "`Store.load(...)` can return `null` or `undefined`"
  }

  find(id: string) {
    if (id === "") {
      return null;
    }
    return { id };
  }

  both(id: string, flag: boolean) {
    const found = this.find(id);
    if (flag && found) {
      return found.id;
    }
    if (!(found instanceof Object)) {
      return "";
    }
    return found.id;
  }

  guarded(id: string) {
    try {
      return this.find(id).id;
    } catch {
      return "";
    }
  }
}
"#,
    );
}

#[test]
fn default_parameters() {
    example(
        "null-dereference-across-calls",
        r"
export class Reporter {
  show(message: string, actions: string[] = []) {
    return message + actions.length;
  }

  fail(message: string) {
    return this.show(message, undefined);
  }
}
",
    );
}

#[test]
fn guards_flags_finally_and_callbacks() {
    example(
        "null-dereference-across-calls",
        r#"
interface Select { value: string; multiple: boolean }

function closest(start: Element | null): Select | null {
  while (start) {
    if (start.tagName === "SELECT") {
      return start as unknown as Select;
    }
    start = start.parentElement;
  }
  return null;
}

function isSelect(e: Select | null): e is Select {
  return !!e && "value" in e;
}

function assertSelect(e: Select | null): asserts e {
  if (!e) {
    throw new Error("no select");
  }
}

export function guarded(start: Element) {
  const s = closest(start);
  if (!isSelect(s)) {
    return "";
  }
  return s.value;
}

export function asserted(start: Element) {
  const s = closest(start);
  assertSelect(s);
  return s.value;
}

export function flagged(start: Element) {
  const s = closest(start);
  const found = s !== null;
  if (!found) {
    return "";
  }
  return s.value;
}

export function unguarded(start: Element) {
  return closest(start).value; // want "`closest(...)` can return `null`"
}

function read(error: { stack: string }): string | null {
  if (!error.stack) {
    return null;
  }
  return error.stack;
}

export function finallyOnly(error: { stack: string }, reset: () => void) {
  let stack;
  try {
    stack = String(error.stack);
  } finally {
    reset();
  }
  return stack.length;
}

export function later(error: { stack: string }, items: string[]) {
  const s = read(error);
  const keys = s === null ? [] : [s];
  if (keys.length === 0) {
    return items;
  }
  return items.map((i) => i + s.length);
}
"#,
    );
}

#[test]
fn patterns_that_always_match() {
    example(
        "null-dereference-across-calls",
        r#"
export function indent(line: string): number {
  return /^ */.exec(line)[0].length;
}

export function spaces(line: string): number {
  return line.match(/^[ \t]*/)[0].length;
}

export function digits(line: string): number {
  return /^\d+/.exec(line)[0].length; // want "`RegExp.exec(...)` can return `null` or `undefined`"
}
"#,
    );
}

#[test]
fn casts_closures_and_exits() {
    example(
        "null-dereference-across-calls",
        r#"
function find(items, key) {
  for (const item of items) {
    if (item.key === key) {
      return item;
    }
  }
  return null;
}

function use(f) {
  return f.call(null);
}

export function cast(items, key) {
  const item = /** @type {Item} */ (find(items, key));
  return item.name;
}

export function loose(items, key) {
  const item = /** @type {Item | null} */ (find(items, key));
  return item.name; // want "`find(...)` can return `null` or `undefined`"
}

export function closure(items) {
  return use(() => items.length);
}

export function exits(items, key) {
  const item = find(items, key);
  if (item === null) {
    process.exit(1);
  }
  return item.name;
}
"#,
    );
}

#[test]
fn assertions_and_optional_chains() {
    example(
        "null-dereference-across-calls",
        r#"
declare function assert(value: unknown, message?: string): asserts value;
declare const Debug: { assert(value: unknown, message?: string): asserts value };

function find(items: { key: string }[], key: string): { key: string } | undefined {
  for (const item of items) {
    if (item.key === key) {
      return item;
    }
  }
  return undefined;
}

export function asserted(items: { key: string }[], key: string) {
  const item = find(items, key);
  assert(item, "missing");
  return item.key;
}

export function debugAsserted(items: { key: string }[], key: string) {
  const item = find(items, key);
  Debug.assert(item !== undefined && item.key !== "", "missing");
  return item.key;
}

export function chained(config: { views?: Record<string, string> }) {
  if (config?.views) {
    return Object.keys(config?.views).length;
  }
  return 0;
}
"#,
    );
}

#[test]
fn typeof_tests() {
    example(
        "null-dereference-across-calls",
        r#"
function name(names: string[], key: string): string | null {
  for (const n of names) {
    if (n.startsWith(key)) {
      return n;
    }
  }
  return null;
}

export function typed(names: string[], key: string) {
  const n = name(names, key);
  return typeof n === "string" && n.includes("://") ? n.length : 0;
}

export function untyped(names: string[], key: string) {
  const n = name(names, key);
  if (typeof n !== "object") {
    return 0;
  }
  return n.length; // want "`name(...)` can return `null` or `undefined`"
}
"#,
    );
}
