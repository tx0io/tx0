use crate::common::example;

#[test]
fn escape_zero_then_digit() {
    example(
        "escape-zero-then-digit",
        r#"
fn f() -> (&'static str, &'static str, &'static str) {
    let bold = "\033[1m"; // want "followed by a digit is NUL and a digit"
    let ok = "\x1b[1m";
    let nul = "a\0";
    (bold, ok, nul)
}
"#,
    );
}
