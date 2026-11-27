mod common;

use common::example;

#[test]
fn nesting_depth() {
    example(
        "nesting-depth",
        r#"
def walk(tree, limit):
    for node in tree:
        if node:
            while limit:
                with node.lock():
                    if node.ready:
                        try:  # want "this `try` in `walk` is nested 6 levels deep, past the limit of 5"
                            return node
                        finally:
                            pass
                limit -= 1
    return None


def flat(items):
    for item in items:
        if item:
            return item
"#,
    );
}
