use crate::common::example_where_comments_matter;

#[test]
fn undocumented_errors() {
    example_where_comments_matter(
        "undocumented-errors",
        r#"
/// Reads the file.
pub fn read(path: &str) -> Result<String, std::io::Error> { // want "the documentation of `read` does not say when it returns an error"
    std::fs::read_to_string(path)
}

/// Writes the file.
///
/// # Errors
///
/// When the file cannot be written.
pub fn write(path: &str) -> std::io::Result<()> {
    std::fs::write(path, "")
}
"#,
    );
}
