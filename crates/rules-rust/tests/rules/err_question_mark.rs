use crate::common::example;

#[test]
fn err_with_question_mark() {
    example(
        "err-with-question-mark",
        r#"
fn f(x: u32) -> Result<u32, String> {
    if x == 0 {
        Err("zero".to_string())?; // want "`Err(..)?` always returns"
    }
    Ok(x)
}
"#,
    );
}
