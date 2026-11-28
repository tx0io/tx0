use crate::common::example;

#[test]
fn inconsistent_digit_grouping() {
    example(
        "inconsistent-digit-grouping",
        r#"
fn f() -> u64 {
    let a = 1_000_00; // want "the digit groups of `1_000_00` have different sizes"
    let b = 100_000;
    let c = 1_0000_0000;
    a + b + c
}
"#,
    );
}
