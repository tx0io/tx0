use crate::common::example;

#[test]
fn float_literal_equality() {
    example(
        "float-literal-equality",
        r#"
fn f(x: f64) -> bool {
    let a = x == 0.1; // want "`0.1` has no exact binary value"
    let b = 0.3_f32 != y; // want "`0.3`"
    let c = x == 0.0;
    let d = x == 0.5;
    let e = x < 0.1;
    a && b && c && d && e
}
"#,
    );
}
