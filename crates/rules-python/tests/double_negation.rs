mod common;

use common::example;

#[test]
fn double_negation() {
    example(
        "double-negation",
        r#"
def flags(x, mask):
    a = not not x  # want "`not not` cancels out; `bool(...)` says the same more plainly"
    b = ~~mask  # want "`~~` cancels out and leaves the value as it was"
    c = not (not x)  # want "`not not` cancels out"
    return a, b, c, not x, -(-mask)
"#,
    );
}
