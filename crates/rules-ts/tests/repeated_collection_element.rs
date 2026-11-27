mod common;

use common::example;

#[test]
fn repeated_collection_element() {
    example(
        "repeated-collection-element",
        r#"
const modes = new Set(["read", "write", "read"]); // want "is already in this set"
const ok = new Set([1, 2, 3]);
const list = ["a", "a"];
"#,
    );
}
