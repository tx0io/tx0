use crate::common::example;

#[test]
fn is_digit_radix_ten() {
    example(
        "is-digit-radix-ten",
        r#"
fn f(c: char) -> bool {
    c.is_digit(10) || c.is_digit(16) // want "`is_ascii_digit()` says this by name"
}
"#,
    );
}
