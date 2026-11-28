use crate::common::example;

#[test]
fn zero_index_method() {
    example(
        "zero-index-method",
        r#"
fn f(v: &[u8]) -> Option<u8> {
    let a = v.iter().nth(0); // want "`nth(0)` is `next()`"
    let b = v.get(0); // want "`get(0)` is `first()`"
    let c = v.get(1);
    a.or(b).or(c).copied()
}
"#,
    );
}
