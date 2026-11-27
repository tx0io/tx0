mod common;

use common::example;

#[test]
fn float_equality() {
    example(
        "float-equality",
        r#"
class Prices {
  boolean same(double a, double b, float c, int n) {
    boolean r = a == b; // want "`a == b` compares floating-point values exactly"
    r = c != 0.5f; // want "`c != 0.5f` compares floating-point values exactly"
    r = a == 0.0;
    r = a != a;
    r = n == 3;
    r = a == n; // want "`a == n` compares floating-point values exactly"
    return r;
  }
}
"#,
    );
}
