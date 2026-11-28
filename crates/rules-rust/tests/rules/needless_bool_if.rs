use crate::common::example;

#[test]
fn needless_bool_if() {
    example(
        "needless-bool-if",
        r#"
fn f(x: u32, opt: Option<u32>) -> bool {
    let a = if x > 3 { true } else { false }; // want "gives the value of its condition"
    let b = if x.is_power_of_two() { false } else { true }; // want "gives the value"
    let c = if let Some(_) = opt { true } else { false };
    let d = if x > 3 { true } else if x < 1 { false } else { true }; // want "gives the value"
    a && b && c && d
}
"#,
    );
}
