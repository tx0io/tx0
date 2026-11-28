use crate::common::example;

#[test]
fn trim_before_split_whitespace() {
    example(
        "trim-before-split-whitespace",
        r#"
fn f(s: &str) -> usize {
    s.trim().split_whitespace().count() + s.split_whitespace().count() // want "`split_whitespace` ignores the whitespace"
}
"#,
    );
}
