use crate::common::example;

#[test]
fn index_outside_tests() {
    example(
        "index-outside-tests",
        r#"
fn first(v: &[u8]) -> u8 {
    let a = v[0]; // want "`v[0]` panics if the index is out of range"
    let b = v.first().copied().unwrap_or(0);
    a + b
}
"#,
    );
}
