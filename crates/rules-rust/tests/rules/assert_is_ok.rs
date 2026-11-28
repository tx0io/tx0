use crate::common::example;

#[test]
fn assert_is_ok() {
    example(
        "assert-is-ok",
        r#"
fn f(r: Result<u8, String>) {
    assert!(r.is_ok()); // want "a failed `is_ok()` assertion hides the value"
    assert!(r.unwrap() > 0);
}
"#,
    );
}
