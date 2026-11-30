use crate::common::example;

#[test]
fn needless_question_mark() {
    example(
        "needless-question-mark",
        r#"
fn read(path: &str) -> Result<String, std::io::Error> {
    Ok(std::fs::read_to_string(path)?) // want "is `std::fs::read_to_string(path)` when the error types agree"
}

fn first(v: &[u8]) -> Option<u8> {
    if v.is_empty() {
        return Some(v.first().copied()?); // want "`Some("
    }
    let x = Some(v.last().copied()?);
    x
}

fn parse(text: &str) -> Result<u32, Box<dyn std::error::Error>> {
    // The turbofish names the error type that `?` converts to.
    Ok::<_, Box<dyn std::error::Error>>(text.parse::<u32>()?)
}
"#,
    );
}
