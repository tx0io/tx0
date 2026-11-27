mod common;

use common::example;

#[test]
fn instance_replaced_by_return() {
    example(
        "instance-replaced-by-return",
        r#"
class Point {
  x = 0;
  constructor(x: number) {
    if (x < 0) {
      return { x: 0 }; // want "this constructor returns a value"
    }
    if (x === 0) {
      return;
    }
    this.x = x;
    const scale = () => {
      return x * 2;
    };
    return this;
  }
}
"#,
    );
}
