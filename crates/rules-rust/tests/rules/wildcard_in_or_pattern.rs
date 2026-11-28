use crate::common::example;

#[test]
fn wildcard_in_or_pattern() {
    example(
        "wildcard-in-or-pattern",
        r#"
fn f(x: Option<u8>) -> u8 {
    match x {
        Some(1) => 1,
        Some(2) | _ => 0, // want "`_` already matches everything"
    }
}
"#,
    );
}
