mod common;

use common::example;

#[test]
fn enum_value_clash() {
    example(
        "enum-value-clash",
        r#"
enum Status {
  Open = 1,
  Closed = 1, // want "`Closed` has the same value as an earlier member"
  Pending = 2,
}
enum Mode { // want "the enum `Mode` mixes number and string values"
  Off = 0,
  On = "on",
}
enum Plain {
  A,
  B,
}
"#,
    );
}
