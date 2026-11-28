use crate::common::example;

#[test]
fn panic_in_function_returning_result() {
    example(
        "panic-in-function-returning-result",
        r#"
fn parse(s: &str) -> Result<u32, String> {
    if s.is_empty() {
        panic!("empty input"); // want "the function returns `Result` but panics here"
    }
    s.parse().map_err(|_| "bad".to_string())
}

fn other(s: &str) -> u32 {
    if s.is_empty() {
        panic!("empty");
    }
    1
}
"#,
    );
}
