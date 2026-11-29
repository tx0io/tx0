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
class Documented extends Base {
  /** Takes the id of a stored record. */
  constructor(id) {
    super(id);
  }
}
class Overloaded extends Base {
  constructor(id: number);
  constructor(id) {
    super(id);
  }
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn constructor_adds_nothing_fixes() {
    let (out, applicabilities) =
        fixes::fixed("constructor-adds-nothing", "class A {\n  constructor() {}\n  run() {}\n}\n");
    assert!(
        applicabilities.iter().all(|a| *a == Applicability::Safe || *a == Applicability::Unsafe),
        "{applicabilities:?}"
    );
    assert_eq!(out, "class A {\n  \n  run() {}\n}\n");
    let derived = "class B extends A {\n  constructor(a) {\n    super(a);\n  }\n}\n";
    let (_, applicabilities) = fixes::fixed("constructor-adds-nothing", derived);
    assert_eq!(applicabilities, [tx0_diagnostics::Applicability::Unsafe]);
}
