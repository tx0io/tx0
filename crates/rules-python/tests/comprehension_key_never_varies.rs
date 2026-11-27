mod common;

use common::example;

#[test]
fn comprehension_key_never_varies() {
    example(
        "comprehension-key-never-varies",
        r#"
def index(items):
    a = {'name': item for item in items}  # want "every element gets the key `'name'`, so the dict ends with one entry"
    b = {item.name: item for item in items}
    return a, b
"#,
    );
}
