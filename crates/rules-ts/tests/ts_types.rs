mod common;

use common::project_example;

#[test]
fn await_of_non_thenable_type() {
    project_example(
        "await-of-non-thenable-type",
        &[
            (
                "src/config.ts",
                r#"export interface Config {
  name: string;
}

export function loadConfig(): Config {
  return { name: "x" };
}

export async function fetchConfig(): Promise<Config> {
  return { name: "x" };
}

export async function untyped() {
  return 1;
}

export function anything(): any {
  return 1;
}

export interface Store {
  read(): Config;
  load(): Promise<Config>;
  count: number;
}
"#,
            ),
            (
                "src/main.ts",
                r#"import { anything, fetchConfig, loadConfig, Store, untyped } from "./config";

export async function main(store: Store, maybe?: Store) {
  const a = await loadConfig(); // want "this value is declared as an object type, not a promise, so `await` waits for nothing"
  const b = await fetchConfig();
  const c = await untyped();
  const d = await anything();
  const e = await store.read(); // want "this value is declared as an object type, not a promise, so `await` waits for nothing"
  const f = await store.load();
  const g = await store.count; // want "this value is declared as `number`, not a promise, so `await` waits for nothing"
  const h = await maybe?.load();
  return [a, b, c, d, e, f, g, h];
}
"#,
            ),
        ],
    );
}

#[test]
fn optional_method_called_unchecked() {
    project_example(
        "optional-method-called-unchecked",
        &[
            (
                "src/handler.ts",
                "export interface Handler {\n  onOpen(): void;\n  onClose?(): void;\n  onError?: (e: Error) => void;\n}\n",
            ),
            (
                "src/use.ts",
                r#"import type { Handler } from "./handler";

export function close(h: Handler) {
  h.onOpen();
  h.onClose(); // want "`Handler` declares `onClose` as optional, but it is called here without a check"
}

export function safe(h: Handler) {
  if (h.onClose) {
    h.onClose();
  }
  h.onError?.(new Error("x"));
}

declare function closable(h: Handler): h is Handler & { onClose(): void };

export function guarded(h: Handler) {
  if (closable(h)) {
    h.onClose();
  }
  return closable(h) ? () => h.onClose() : undefined;
}

class Base implements Handler {
  onOpen(): void {}
  onClose(): void {}
}

class Impl extends Base {}

export function viaClass(i: Impl) {
  i.onClose();
}
"#,
            ),
        ],
    );
}

#[test]
fn comparison_of_unrelated_declared_types() {
    project_example(
        "comparison-of-unrelated-declared-types",
        &[
            (
                "src/model.ts",
                "export interface User {\n  id: string;\n}\n\nexport interface Order {\n  userId: number;\n  ownerId?: string;\n}\n\nexport interface Store {\n  get(key: string): string;\n  get(key: number): number;\n}\n",
            ),
            (
                "src/use.ts",
                r#"import { Order, Store, User } from "./model";

export function owns(user: User, order: Order, store: Store): boolean {
  if (order.ownerId === user.id || store.get(1) === order.userId) {
    return true;
  }
  return user.id === order.userId; // want "`===` compares `string` with `number`, which are never the same value"
}
"#,
            ),
        ],
    );
}

#[test]
fn object_stringified_without_to_string() {
    project_example(
        "object-stringified-without-to-string",
        &[
            (
                "src/model.ts",
                "export interface User {\n  name: string;\n}\n\nexport class Money {\n  constructor(readonly cents: number) {}\n  toString(): string {\n    return `${this.cents}`;\n  }\n}\n\nexport enum Color {\n  Red = \"red\",\n}\n",
            ),
            (
                "src/use.ts",
                r#"import { Color, Money, User } from "./model";

export function show(user: User, price: Money, color: Color): string {
  const shade = `color: ${color}`;
  const line = `user: ${user}`; // want "this `User` turns into `[object Object]` as a string"
  const tail = "by " + user; // want "this `User` turns into `[object Object]` as a string"
  return line + `${user.name} ${price}` + tail + shade;
}
"#,
            ),
        ],
    );
}
