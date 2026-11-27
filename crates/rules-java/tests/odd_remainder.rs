mod common;

use common::example;

#[test]
fn odd_remainder() {
    example(
        "odd-remainder",
        r#"
class Parity {
  boolean odd(int n, long m, String s) {
    boolean r = n % 2 == 1; // want "`n % 2 == 1` is false for negative odd numbers"
    r = 1 != m % 2; // want "`1 != m % 2` is false for negative odd numbers"
    r = n % 2 != 0;
    r = s.length() % 2 == 1;
    return r;
  }
}
"#,
    );
}
