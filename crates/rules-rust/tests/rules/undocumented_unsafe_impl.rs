use crate::common::example_where_comments_matter;

#[test]
fn undocumented_unsafe_impl() {
    example_where_comments_matter(
        "undocumented-unsafe-impl",
        r#"
struct Handle(*mut u8);

unsafe impl Send for Handle {} // want "does not say why it is sound"

// SAFETY: the pointer is only used behind a mutex.
unsafe impl Sync for Handle {}

impl Clone for Handle {
    fn clone(&self) -> Self {
        Handle(self.0)
    }
}
"#,
    );
}
