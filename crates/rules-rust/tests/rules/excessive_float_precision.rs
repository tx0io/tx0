use crate::common::example;

#[test]
fn float_literal_too_precise() {
    example(
        "float-literal-too-precise",
        r#"
fn f() -> f64 {
    let a = 0.123456789012345678901; // want "has 21 significant digits; its type keeps about 17"
    let b = 1.5f32;
    a + f64::from(b)
}
"#,
    );
}
