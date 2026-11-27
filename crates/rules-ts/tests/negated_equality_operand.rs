mod common;

use common::example;

#[test]
fn negated_equality_operand() {
    example(
        "negated-equality-operand",
        r#"
function check(status: string, ready: boolean, other: boolean) {
  if (!status === "done") { // want "`!` applies to `status` only; did you mean `!(status === "
    return 1;
  }
  const a = !ready === other; // want "`!` applies to `ready` only"
  return a || !ready === false || !ready === !other;
}
"#,
    );
}
