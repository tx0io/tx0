use crate::common::example;

#[test]
fn expect_outside_tests() {
    example(
        "expect-outside-tests",
        r#"
fn parse(s: &str) -> u32 {
    s.parse().expect("validated by the caller") // want "`expect()` panics"
}

#[test]
fn parses() {
    assert_eq!(parse("1"), "1".parse().expect("number"));
}
"#,
    );
}
