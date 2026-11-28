use crate::common::example;

#[test]
fn filter_then_next() {
    example(
        "filter-then-next",
        r#"
fn f(v: &[u8]) -> Option<&u8> {
    let a = v.iter().filter(|x| **x > 2).next(); // want "`filter(..).next()` is `find(..)`"
    let b = v.iter().find(|x| **x > 2);
    a.or(b)
}
"#,
    );
}
