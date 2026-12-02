mod common;

use common::example;

#[test]
fn needless_non_null() {
    example(
        "needless-non-null",
        r#"
function f(value: string | undefined) {
  const a = "label"!; // want "this value can never be `null` or `undefined`"
  const b = new Map()!; // want "this value can never be `null` or `undefined`"
  const d = value!!; // want "this value is already asserted with `!`"
  const c = value!;
  return [a, b, c];
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn needless_non_null_fixes() {
    let (out, applicabilities) = fixes::fixed("needless-non-null", "const a = [1]!;\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const a = [1];\n");
}
