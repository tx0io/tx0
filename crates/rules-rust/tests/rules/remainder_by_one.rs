use crate::common::example;

#[test]
fn remainder_by_one() {
    example(
        "remainder-by-one",
        r#"
fn f(n: u32, x: f64) -> (u32, f64) {
    let a = n % 1; // want "`n % 1` is always zero"
    let b = n % 2;
    let c = x % 1.0;
    (a + b, c)
}
"#,
    );
}
