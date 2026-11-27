/// <reference types="node" />
declare const VERSION: string;
export declare function create(options?: Options): Instance;
export interface Options { debug?: boolean }
export declare class Instance {
  private constructor();
  run(): Promise<void>;
  static readonly default: Instance;
}
declare namespace NodeJS {
  interface Global {}
}
export type Callback = (error: Error | null) => void;
export {};
