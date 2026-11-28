use crate::common::example;

#[test]
fn nan_comparison() {
    example(
        "nan-comparison",
        r#"
fn check(x: f64, y: f32) -> bool {
    let a = x == f64::NAN; // want "always false"
    let b = std::f32::NAN != y; // want "always true"
    let c = x < f64::NAN; // want "always false"
    let d = x.is_nan();
    let e = x == f64::INFINITY;
    a || b || c || d || e
}
"#,
    );
}
