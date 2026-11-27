mod common;

use common::example;

#[test]
fn constructor_adds_nothing() {
    example(
        "constructor-adds-nothing",
        r#"
class Base {
  constructor(public id: number) {}
}
class Plain {
  constructor() {} // want "this constructor does nothing the implicit one would not"
}
class Child extends Base {
  constructor(id) { // want "this constructor does nothing the implicit one would not"
    super(id);
  }
}
class Rest extends Base {
  constructor(...args) { // want "this constructor does nothing the implicit one would not"
    super(...args);
  }
}
class Narrowed extends Base {
  constructor(id: 1 | 2) {
    super(id);
  }
}
class Hidden {
  private constructor() {}
}
class Prop {
  constructor(readonly name: string) {}
}
"#,
    );
}

mod fixes;

#[test]
fn constructor_adds_nothing_fixes() {
    let (out, _) = fixes::fixed("constructor-adds-nothing", "class A {\n  constructor() {}\n  run() {}\n}\n");
    assert_eq!(out, "class A {\n  \n  run() {}\n}\n");
}
