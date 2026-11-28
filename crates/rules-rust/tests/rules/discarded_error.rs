use crate::common::example;

#[test]
fn discarded_error() {
    example(
        "discarded-error",
        r#"
fn f(path: &str) {
    std::fs::remove_file(path).ok(); // want "the error of `std::fs::remove_file(path)` is thrown away"
    let _ = std::fs::remove_file(path);
    let gone = std::fs::remove_file(path).ok();
}
"#,
    );
}
