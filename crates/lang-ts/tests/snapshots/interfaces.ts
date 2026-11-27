interface Point extends Base, Other<T> {
  readonly x: number;
  y?: number;
  (arg: string): void;
  new (value: number): Point;
  method<T>(value: T): T;
  optional?(): void;
  [index: number]: string;
  get size(): number;
  set size(value: number);
  "quoted": boolean, 1: never
}
