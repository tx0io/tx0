mod common;

use common::example;

#[test]
fn modified_while_iterating() {
    example(
        "modified-while-iterating",
        r#"
def prune(cache, items, seen):
    for key in cache:
        if cache[key] is None:
            del cache[key]  # want "this changes `cache` while the loop walks it"
    for key, value in seen.items():
        seen.pop(key)  # want "this changes `seen` while the loop walks it"
    for item in items:
        if item:
            items.remove(item)  # want "this changes `items` while the loop walks it"
    for item in items:
        items.append(item)
    for key in list(cache):
        del cache[key]
    for item in items:
        if item:
            items.remove(item)
            break
"#,
    );
}
