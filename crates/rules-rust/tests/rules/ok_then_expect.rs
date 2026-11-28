use crate::common::example;

#[test]
fn ok_then_unwrap() {
    example(
        "ok-then-unwrap",
        r#"
fn f(r: Result<u32, String>, s: Result<u32, String>) -> u32 {
    r.ok().expect("a number") + s.expect("a number") // want "`.ok().expect()` drops the error"
}
"#,
    );
}
