use crate::common::example;

#[test]
fn swap_loses_value() {
    example(
        "swap-loses-value",
        r#"
fn f(mut a: i32, mut b: i32) -> i32 {
    a = b;
    b = a; // want "this does not swap"
    let t = a;
    a = b;
    b = t;
    a + b
}
"#,
    );
}
