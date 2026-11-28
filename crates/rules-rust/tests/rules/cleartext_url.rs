use crate::common::example;

#[test]
fn cleartext_url() {
    example(
        "cleartext-url",
        r#"
const API: &str = "http://api.service.io/v1"; // want "plain `http`"
const LOCAL: &str = "http://localhost:8080";
const SAFE: &str = "https://api.service.io/v1";
"#,
    );
}
