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

#[test]
fn trivial_type_constraint_fixes() {
    let (out, _) = fixes::fixed("trivial-type-constraint", "function f<T extends any>(x: T) {}\n");
    assert_eq!(out, "function f<T>(x: T) {}\n");
}
