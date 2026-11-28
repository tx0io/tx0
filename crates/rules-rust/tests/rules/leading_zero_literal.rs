use crate::common::example;

#[test]
fn leading_zero_literal() {
    example(
        "leading-zero-literal",
        r#"
fn modes() -> [u32; 6] {
    [0755, 0o755, 0, 00, 10, 1_0] // want "`0755` is decimal, not octal"
}
"#,
    );
}
