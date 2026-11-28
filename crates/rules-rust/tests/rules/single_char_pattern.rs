use crate::common::example;

#[test]
fn one_char_string_pattern() {
    example(
        "one-char-string-pattern",
        r#"
fn f(s: &str) -> bool {
    let parts: Vec<&str> = s.split(",").collect(); // want "`','` as a `char` is a faster pattern"
    s.contains("ab") || s.starts_with('x') || parts.is_empty()
}
"#,
    );
}
