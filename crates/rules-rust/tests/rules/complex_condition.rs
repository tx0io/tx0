use crate::common::example;

#[test]
fn complex_condition() {
    example(
        "complex-condition",
        r#"
fn f(a: bool, b: bool, c: bool, d: bool, e: bool, g: bool) -> bool {
    let x = a && b || c && d || e && g; // want "this condition has 5 `&&` and `||` operators, more than 4"
    let y = a && b && c && (d || e);
    x || y
}
"#,
    );
}
