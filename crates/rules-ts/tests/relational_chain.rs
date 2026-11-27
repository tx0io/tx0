mod common;

use common::example;

#[test]
fn relational_chain() {
    example(
        "relational-chain",
        r#"
function inRange(x: number, a: number, b: number) {
  if (0 < x < 10) { // want "comparisons do not chain; did you mean `0 < x && x < 10`?"
    return true;
  }
  return a <= x && x <= b;
}
"#,
    );
}
