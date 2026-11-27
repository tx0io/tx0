mod common;

use common::example;

#[test]
fn unused_variable() {
    example(
        "unused-variable",
        r#"
def compute(items, log):
    total = sum(items)  # want "`total` is assigned but never read"
    count = len(items)
    first, rest = items[0], items[1:]
    _ignored = log()
    result = 0  # want "`result` is assigned but never read"
    result = count + 1

    def inner():
        return count

    return inner, rest


def dynamic():
    value = 1
    return locals()


TOTAL = 0
"#,
    );
}
