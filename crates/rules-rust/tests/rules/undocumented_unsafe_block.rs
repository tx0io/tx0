use crate::common::example_where_comments_matter;

#[test]
fn undocumented_unsafe_block() {
    example_where_comments_matter(
        "undocumented-unsafe-block",
        r#"
fn f(p: *const u8, v: &[u8]) -> u8 {
    let a = unsafe { *p }; // want "does not say why it is sound"
    // SAFETY: the caller guarantees that `p` is valid.
    let b = unsafe { *p };
    let c = unsafe {
        // SAFETY: the index is checked above.
        *v.get_unchecked(0)
    };
    a + b + c
}
"#,
    );
}
