use crate::common::example_where_comments_matter;

#[test]
fn empty_doc_comment() {
    example_where_comments_matter(
        "empty-doc-comment",
        r#"
///
fn f() {} // want "the documentation comment is empty"

/// Does a thing.
fn g() {}
"#,
    );
}
