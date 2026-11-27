mod common;

use common::example;

#[test]
fn nan_equality_test() {
    example(
        "nan-equality-test",
        r#"
function check(value: number) {
  if (value === NaN) { // want "comparing with `NaN` is always false"
    return 1;
  }
  if (Number.NaN !== value) { // want "comparing with `Number.NaN` is always true"
    return 2;
  }
  switch (value) {
    case NaN: // want "`case NaN` never matches"
      return 3;
  }
  return Number.isNaN(value) || value < globalThis.NaN; // want "comparing with `globalThis.NaN` is always false"
}

function shadowed(NaN: number, value: number) {
  return value === NaN;
}
"#,
    );
}

mod fixes;

#[test]
fn nan_equality_test_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let (out, applicabilities) =
        fixes::fixed("nan-equality-test", "const a = x == NaN;\nconst b = x !== NaN;\n");
    assert_eq!(out, "const a = Number.isNaN(x);\nconst b = !Number.isNaN(x);\n");
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}
