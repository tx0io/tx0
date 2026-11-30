mod common;

use common::{example, example_at};

#[test]
fn exported_api_any() {
    example(
        "exported-api-any",
        r#"
export function parse(input: any): Record<string, any> { // want "`parse` is exported with `any` in its signature"
  const local: any = input;
  return local as any;
}
export const toList = (items: any[]): string[] => items.map(String); // want "`toList` is exported with `any` in its signature"
export interface Options {
  extra: any; // want "`Options` is exported with `any` in its signature"
  name: string;
  [key: string]: any;
}
export type Event = [string, ...any[]];
export class Store {
  private cache: any = {};
  value: any; // want "`Store` is exported with `any` in its signature"
  constructor(protected backend: any) {}
  get(key: string): unknown {
    return this.cache[key];
  }
}
export type Handler<T extends (...args: any[]) => any> = T;
export type Unwrap<T> = T extends Promise<infer U> ? U : any;
function helper(x: any) {
  return x;
}
export const config = { debug: false } as any;
export function run() {
  return helper(1);
}
"#,
    );
}

#[test]
fn exported_api_any_in_declarations() {
    example_at(
        "exported-api-any",
        "types/lib.d.ts",
        "
export declare function legacy(input: any): void;
",
    );
}
