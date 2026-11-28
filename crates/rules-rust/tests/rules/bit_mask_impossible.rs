use crate::common::example;

#[test]
fn bit_mask_comparison_constant() {
    example(
        "bit-mask-comparison-constant",
        r#"
fn f(x: u32) -> bool {
    let a = x & 4 == 1; // want "is always false"
    let b = x | 2 != 1; // want "is always true"
    let c = x & 6 == 2;
    a || b || c
}
"#,
    );
}
