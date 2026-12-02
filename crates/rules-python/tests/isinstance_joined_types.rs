mod common;

use common::example;

#[test]
fn isinstance_joined_types() {
    example(
        "isinstance-joined-types",
        r#"
def f(value, kind):
    if isinstance(value, list or tuple):  # want "`list or tuple` is one class, the first of them, so `isinstance` checks only that one"
        return 1
    if issubclass(kind, (int and float)):  # want "`int and float` is one class, the last of them, so `issubclass` checks only that one"
        return 2
    if isinstance(value, (list, tuple)) or isinstance(value, set):
        return 3
    if isinstance(value, list | tuple):
        return 4
    return isinstance(value, dict) and value


def g(isinstance, value):
    return isinstance(value, list or tuple)
"#,
    );
}
