use crate::common::example;

#[test]
fn float_literal_cast_to_integer() {
    example(
        "float-literal-cast-to-integer",
        r#"
fn f() -> u32 {
    let a = 2.5 as u32; // want "`2.5 as u32` drops the fraction"
    let b = 2.0 as u32;
    a + b
}
"#,
    );
}
