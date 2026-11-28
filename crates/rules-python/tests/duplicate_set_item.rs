mod common;

use common::example;

#[test]
fn duplicate_set_item() {
    example(
        "duplicate-set-item",
        r#"
def modes(x, y):
    a = {'read', 'write', 'read'}  # want "`'read'` is already in this set"
    b = {x.mode, y, x.mode}  # want "`x.mode` is already in this set"
    c = {1, 2, 3}
    d = {'a', "a"}  # want "is already in this set"
    e = {f(), f()}
    return a, b, c, d, e
"#,
    );
}
