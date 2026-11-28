use crate::common::example;

#[test]
fn char_literal_cast_to_byte() {
    example(
        "char-literal-cast-to-byte",
        r#"
fn f(c: char) -> u8 {
    let a = 'a' as u8; // want "`'a' as u8` is the byte literal `b'a'`"
    let b = c as u8;
    a + b + b'x'
}
"#,
    );
}
