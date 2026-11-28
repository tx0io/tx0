use crate::common::example;

#[test]
fn zero_divided_by_zero() {
    example(
        "zero-divided-by-zero",
        r#"
fn f(x: f64) -> f64 {
    let nan = 0.0 / 0.0; // want "`0.0 / 0.0` is NaN"
    nan + x / 0.0 + f64::NAN
}
"#,
    );
}
