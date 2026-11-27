enum Color { Red, Green = "g", Blue = 1 << 2, }
const enum Flags { None = 0, All = ~0 }
declare enum Ambient { A }
namespace Outer.Inner {
  export const x = 1;
  namespace Deeper {}
}
module Legacy {}
declare module "external" {
  export function f(): void;
}
declare module "shorthand";
declare global {
  interface Window { custom: string }
}
declare const version: string;
declare let mutable: number;
declare function ambient(): void;
declare class AmbientClass {}
