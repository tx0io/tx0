use crate::common::example;

#[test]
fn bytes_count() {
    example(
        "bytes-count",
        r#"
fn f(s: &str) -> usize {
    s.bytes().count() + s.chars().count() // want "`len()` gives the number of bytes directly"
}
"#,
    );
}
