use crate::common::example;

#[test]
fn ignored_test_without_reason() {
    example(
        "ignored-test-without-reason",
        r#"
#[test]
#[ignore] // want "the test is ignored without a reason"
fn slow() {}

#[test]
#[ignore = "needs a database"]
fn db() {}
"#,
    );
}
