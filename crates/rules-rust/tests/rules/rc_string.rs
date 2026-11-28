use crate::common::example;

#[test]
fn shared_owned_buffer() {
    example(
        "shared-owned-buffer",
        r#"
use std::sync::Arc;

fn f(a: Arc<String>, b: Arc<str>) {} // want "`Arc<str>` holds the data with one allocation less"
"#,
    );
}
