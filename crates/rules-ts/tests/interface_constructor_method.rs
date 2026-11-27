mod common;

use common::example;

#[test]
fn interface_constructor_method() {
    example(
        "interface-constructor-method",
        r#"
interface Shape {
  constructor(size: number): Shape; // want "`constructor` here is a method name"
  new (size: number): Shape;
  area(): number;
}
"#,
    );
}
