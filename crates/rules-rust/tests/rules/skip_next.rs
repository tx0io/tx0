use crate::common::example;

#[test]
fn skip_then_next() {
    example(
        "skip-then-next",
        r#"
fn f(v: &[u32]) -> Option<&u32> {
    v.iter().skip(2).next() // want "`.skip(n).next()` is `.nth(n)`"
}
"#,
    );
}
