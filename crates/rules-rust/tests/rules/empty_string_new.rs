use crate::common::example;

#[test]
fn empty_string_by_conversion() {
    example(
        "empty-string-by-conversion",
        r#"
fn f() -> (String, String, String) {
    let a = "".to_string(); // want "`String::new()` makes an empty string"
    let b = String::from(""); // want "`String::new()` makes an empty string"
    (a, b, String::new())
}
"#,
    );
}
