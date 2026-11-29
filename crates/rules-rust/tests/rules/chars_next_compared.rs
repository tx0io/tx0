use crate::common::example;

#[test]
fn first_char_compared() {
    example(
        "first-char-compared",
        r#"
fn f(s: &str) -> bool {
    let a = s.chars().next() == Some('#'); // want "`starts_with` checks this directly"
    let b = s.chars().last() != Some('/'); // want "`ends_with` checks this directly"
    a || b
}
"#,
    );
}
