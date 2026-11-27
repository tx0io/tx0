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

#[test]
fn needless_non_null_fixes() {
    let (out, _) = fixes::fixed("needless-non-null", "const a = [1]!;\n");
    assert_eq!(out, "const a = [1];\n");
}
