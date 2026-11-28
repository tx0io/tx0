use crate::common::example;

#[test]
fn invisible_character_in_literal() {
    example(
        "invisible-character-in-literal",
        "
fn f() -> (&'static str, &'static str) {
    let a = \"admin\u{200B}\"; // want \"the literal holds the invisible character U+200B\"
    let b = \"admin\";
    (a, b)
}
",
    );
}
