mod common;

use common::example;

#[test]
fn not_implemented_truth() {
    example(
        "not-implemented-truth",
        r#"
def merge(left, right, fallback):
    result = left.__add__(right)
    if NotImplemented:  # want "`NotImplemented` is used as a truth value"
        return fallback
    value = NotImplemented or fallback  # want "`NotImplemented` is used as a truth value"
    if result is NotImplemented:
        return fallback
    return value or NotImplemented
"#,
    );
}
