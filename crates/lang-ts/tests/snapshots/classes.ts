@sealed
export abstract class Shape<T extends object = {}> extends Base<T> implements Drawable, Sized {
  #id = 0;
  static count: number;
  declare readonly kind: string;
  protected abstract area(): number;
  public name?: string;
  value!: T;
  accessor size = 1;
  [key: string]: unknown;
  static {
    Shape.count = 0;
  }
  constructor(private readonly x: number, public y = 2) {
    super();
  }
  @logged
  get id(): number { return this.#id; }
  set id(value) { this.#id = value; }
  static async *items(): AsyncGenerator<number> {}
  override toString() { return ""; }
  [Symbol.iterator]() {}
  "quoted"() {}
  42: number;
  #secret() {}
  @dec() @other.dec field;
}
