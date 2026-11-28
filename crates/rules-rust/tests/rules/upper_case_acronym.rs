use crate::common::example;

#[test]
fn upper_case_acronym_in_name() {
    example(
        "upper-case-acronym-in-name",
        r#"
struct HTTPServer; // want "`HTTPServer` writes an acronym in capitals"
struct HttpServer;
enum IO {}
"#,
    );
}
