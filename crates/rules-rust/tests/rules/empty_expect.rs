use crate::common::example;

#[test]
fn expect_without_message() {
    example(
        "expect-without-message",
        r#"
fn f(o: Option<u32>) -> u32 {
    o.expect("") + o.expect("a value") // want "`expect` is given an empty message"
}
"#,
    );
}
