mod common;

use common::example;

#[test]
fn too_many_returns() {
    example(
        "too-many-returns",
        r#"
def code(kind):  # want "`code` has 7 `return` statements, more than the limit of 6"
    if kind == "a":
        return 1
    if kind == "b":
        return 2
    if kind == "c":
        return 3
    if kind == "d":
        return 4
    if kind == "e":
        return 5
    if kind == "f":
        return 6
    return 0


def few(kind):
    if kind:
        return 1
    return 0
"#,
    );
}
