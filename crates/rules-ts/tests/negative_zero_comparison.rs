mod common;

use common::example;

#[test]
fn negative_zero_comparison() {
    example(
        "negative-zero-comparison",
        r#"
function check(value: number) {
  if (value === -0) { // want "`value === -0` treats `-0` and `0` alike"
    return 1;
  }
  if (-0.0 < value) { // want "`-0.0 < value` treats `-0` and `0` alike"
    return 2;
  }
  return Object.is(value, -0) || value === 0 || value === -1;
}
"#,
    );
}
