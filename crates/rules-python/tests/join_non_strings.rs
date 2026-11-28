mod common;

use common::example;

#[test]
fn join_non_strings() {
    example(
        "join-non-strings",
        r#"
def render(names):
    a = ", ".join([1, 2, 3])  # want "`str.join` raises `TypeError` for `1`, which is not a string"
    b = "-".join(("a", None))  # want "`str.join` raises `TypeError` for `None`"
    c = ", ".join(["a", "b"])
    d = ", ".join(str(n) for n in names)
    return a, b, c, d
"#,
    );
}
