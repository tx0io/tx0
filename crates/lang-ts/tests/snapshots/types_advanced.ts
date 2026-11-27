type Cond<T> = T extends string ? "s" : T extends number ? "n" : never;
type Inferred<T> = T extends Promise<infer U> ? U : T;
type Constrained<T> = T extends [infer H extends string, ...infer R] ? H : never;
type Mapped<T> = { readonly [K in keyof T]?: T[K] };
type Removed<T> = { -readonly [K in keyof T]-?: T[K] };
type Renamed<T> = { [K in keyof T as `get${Capitalize<K & string>}`]: () => T[K] };
type Template = `prefix-${string}-${number}`;
type Fn = (a: string, b?: number) => void;
type Ctor = new (...args: any[]) => object;
type AbstractCtor = abstract new () => object;
type Generic = <T>(value: T) => T;
type Imported = import("./module").Thing<string>;
type Queried = typeof import("./module");
type Instance = typeof factory<string>;
declare function isString(x: unknown): x is string;
declare function assert(x: unknown): asserts x;
declare function assertIs(x: unknown): asserts x is string;
declare class Node { isLeaf(): this is Leaf; }
type Doc = ?string | *;
