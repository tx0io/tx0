mod common;

use common::example;

#[test]
fn compare_to_true_false() {
    example(
        "compare-to-true-false",
        r#"
function check(done: boolean, visible: boolean) {
  if (done === true) { // want "comparing with `true` restates the value"
    return 1;
  }
  return visible == false || done; // want "comparing with `false` restates the value"
}
"#,
    );
}
