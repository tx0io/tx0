use crate::common::example;

#[test]
fn error_cause_discarded() {
    example(
        "error-cause-discarded",
        r#"
fn f(s: &str) -> Result<u32, String> {
    let a: u32 = s.parse().map_err(|_| "bad number".to_string())?; // want "the original error is dropped"
    s.parse().map_err(|e| format!("bad number: {e}"))
}
"#,
    );
}
