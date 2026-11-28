use crate::common::example;

#[test]
fn shift_precedence() {
    example(
        "shift-precedence",
        r#"
fn masks(n: u32, x: u32) -> u32 {
    let a = 1 << n - 1; // want "`n - 1` is computed before the shift"
    let b = x + 1 >> 2; // want "`x + 1` is computed before the shift"
    let c = 1 << (n - 1);
    let d = (x << 2) + 1;
    a | b | c | d
}
"#,
    );
}
