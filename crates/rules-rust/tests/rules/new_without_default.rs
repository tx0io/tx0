use crate::common::example;

#[test]
fn new_without_default() {
    example(
        "new-without-default",
        r#"
pub struct Cache;

impl Cache {
    pub fn new() -> Self { // want "`Cache::new()` takes no arguments but `Cache` has no `Default`"
        Cache
    }
}

#[derive(Default)]
pub struct Store;

impl Store {
    pub fn new() -> Self {
        Store
    }
}
"#,
    );
}
