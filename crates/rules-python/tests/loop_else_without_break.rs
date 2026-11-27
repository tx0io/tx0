mod common;

use common::example;

#[test]
fn loop_else_without_break() {
    example(
        "loop-else-without-break",
        r#"
def find(items, key):
    for item in items:
        if item == key:
            return item
    else:  # want "the loop has no `break`, so this `else` block runs whenever the loop ends"
        return None


def search(items, key):
    for item in items:
        if item == key:
            break
    else:
        return None
    while items:
        for other in items:
            break
        items.pop()
    else:  # want "the loop has no `break`"
        return key
"#,
    );
}
