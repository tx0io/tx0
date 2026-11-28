use crate::common::example;

#[test]
fn string_literal_as_bytes() {
    example(
        "string-literal-as-bytes",
        r#"
fn f(s: &str) -> usize {
    let a = "magic".as_bytes(); // want "is the byte literal"
    a.len() + s.as_bytes().len()
}
"#,
    );
}
