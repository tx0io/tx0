use crate::common::example;

#[test]
fn multiply_by_minus_one() {
    example(
        "multiply-by-minus-one",
        r#"
fn f(x: i32) -> i32 {
    let a = x * -1; // want "multiplying by -1 is negation"
    a + -x + x * 2
}
"#,
    );
}
