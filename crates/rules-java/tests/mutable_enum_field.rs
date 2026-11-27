mod common;

use common::example;

#[test]
fn mutable_enum_field() {
    example(
        "mutable-enum-field",
        r#"
enum Level {
  LOW, HIGH;

  private int hits; // want "`hits` can change, and every use of the enum constant shares it"
  private final String label = "x";
  private static int total;
}
"#,
    );
}
