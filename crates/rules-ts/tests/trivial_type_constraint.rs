mod common;

use common::example;

#[test]
fn trivial_type_constraint() {
    example(
        "trivial-type-constraint",
        r#"
function wrap<T extends unknown>(value: T) { // want "every type extends `unknown`, so this constrains nothing"
  return [value];
}
function keep<T extends object>(value: T) {
  return value;
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn trivial_type_constraint_fixes() {
    let (out, applicabilities) =
        fixes::fixed("trivial-type-constraint", "function f<T extends any>(x: T) {}\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "function f<T>(x: T) {}\n");
}
