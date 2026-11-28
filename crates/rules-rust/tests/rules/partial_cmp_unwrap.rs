use crate::common::example;

#[test]
fn partial_cmp_unwrap() {
    example(
        "partial-cmp-unwrap",
        r#"
fn f(v: &mut [f64]) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap()); // want "`partial_cmp(..).unwrap()` panics on NaN"
    v.sort_by(|a, b| a.total_cmp(b));
}
"#,
    );
}
