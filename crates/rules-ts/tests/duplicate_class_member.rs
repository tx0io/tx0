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

#[test]
fn duplicate_class_member_keys() {
    example(
        "duplicate-class-member",
        r#"
class Keys {
  1() {}
  "1"() {} // want "`"1"` is defined again"
  0x10() {}
  16() {} // want "`16` is defined again"
  1.5() {}
  1.5() {}
  1e21() {}
  1e21() {}
  @logged
  run() {}
  @logged
  run() {} // want "`run` is defined again"
}

declare function logged(target: unknown, context: unknown): void;
"#,
    );
}
