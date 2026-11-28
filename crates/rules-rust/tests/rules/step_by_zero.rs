use crate::common::example;

#[test]
fn step_by_zero() {
    example(
        "step-by-zero",
        r#"
fn f() {
    for i in (0..10).step_by(0) { // want "`step_by(0)` panics"
        g(i);
    }
    for i in (0..10).step_by(2) {
        g(i);
    }
}
"#,
    );
}
