use crate::common::example;

#[test]
fn unchecked_utf8_conversion() {
    example(
        "unchecked-utf8-conversion",
        r#"
fn f(b: &[u8]) -> &str {
    unsafe { std::str::from_utf8_unchecked(b) } // want "the bytes are not checked to be UTF-8"
}
"#,
    );
}
