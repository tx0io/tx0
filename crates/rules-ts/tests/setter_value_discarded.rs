mod common;

use common::example;

#[test]
fn setter_value_discarded() {
    example(
        "setter-value-discarded",
        r#"
class Box {
  private v = 0;
  set value(v: number) {
    if (v < 0) {
      return;
    }
    return (this.v = v); // want "the value returned from a setter is ignored"
  }
  set other(v: number) {
    const check = () => {
      return v > 0;
    };
    this.v = v;
  }
}
"#,
    );
}
