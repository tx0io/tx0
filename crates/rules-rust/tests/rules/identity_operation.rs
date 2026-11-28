use crate::common::example;

#[test]
fn identity_operation() {
    example(
        "identity-operation",
        r#"
fn f(x: u32, y: u32) -> u32 {
    let a = x + 0; // want "`x + 0` is just `x`"
    let b = 1 * y; // want "`1 * y` is just `y`"
    let c = x << 0; // want "is just `x`"
    let d = 0 - x;
    let e = x * 2;
    a + b + c + d + e
}
"#,
    );
}
