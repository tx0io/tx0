mod common;

use common::example;

#[test]
fn octal_literal() {
    example(
        "octal-literal",
        r#"
class Codes {
  int a = 010; // want "`010` is octal, so its value is 8"
  int b = 10;
  int c = 0;
  int d = 0x10;
  double e = 0.5;
  long f = 0L;
}
"#,
    );
}
