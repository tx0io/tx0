mod common;

use common::example;

#[test]
fn duplicate_class_member() {
    example(
        "duplicate-class-member",
        r#"
class Service {
  start() {
    return 1;
  }
  stop() {}
  start() { // want "`start` is defined again"
    return 2;
  }
  get value() { return 1; }
  set value(v: number) {}
  static stop() {}
  load(x: string): void;
  load(x: number): void;
  load(x: unknown) {}
  field = 1;
  "field" = 2; // want "`"field"` is defined again"
  declared: number;
  declared: number;
}

declare class Ambient {
  run(): void;
  run(): void;
}
"#,
    );
}
