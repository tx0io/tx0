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
        r#"
export class Reporter {
  show(message: string, actions: string[] = []) {
    return message + actions.length;
  }

  fail(message: string) {
    return this.show(message, undefined);
  }
}
"#,
    );
}
