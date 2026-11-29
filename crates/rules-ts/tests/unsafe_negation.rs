mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability;

#[test]
fn unsafe_negation() {
    example(
        "unsafe-negation",
        r#"
function check(key: string, object: object, value: unknown) {
  if (!key in object) { // want "`!` applies to `key` only; did you mean `!(key in object)`?"
    return 1;
  }
  if (!value instanceof Error) { // want "did you mean `!(value instanceof Error)`?"
    return 2;
  }
  return !(key in object) || !(value instanceof Error);
}
"#,
    );
}

#[test]
fn the_fix_negates_the_whole_test() {
    let (out, applicabilities) = fixes::fixed("unsafe-negation", "const a = !key in object;\n");
    assert_eq!(
        (out.as_str(), applicabilities),
        ("const a = !(key in object);\n", vec![Applicability::Unsafe])
    );
}
