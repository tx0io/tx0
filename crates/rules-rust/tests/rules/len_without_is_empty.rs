use crate::common::example;

#[test]
fn len_without_is_empty() {
    example(
        "len-without-is-empty",
        r#"
pub struct Bag(Vec<u8>);

impl Bag {
    pub fn len(&self) -> usize { // want "`len()` has no `is_empty()` next to it"
        self.0.len()
    }
}
"#,
    );
}
