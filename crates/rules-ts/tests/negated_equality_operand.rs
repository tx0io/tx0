mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability;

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

#[test]
fn the_fix_negates_the_whole_comparison() {
    let (out, applicabilities) = fixes::fixed("negated-equality-operand", "const a = !ready === other;\n");
    assert_eq!(
        (out.as_str(), applicabilities),
        ("const a = !(ready === other);\n", vec![Applicability::Unsafe])
    );
}
