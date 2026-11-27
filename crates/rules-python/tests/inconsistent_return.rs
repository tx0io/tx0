mod common;

use common::example;

#[test]
fn inconsistent_return() {
    example(
        "inconsistent-return",
        r#"
def find(items, key):  # want "`find` returns a value on some paths and `None` by falling off its end on others"
    for item in items:
        if item == key:
            return item


def first(items):  # want "`first` returns a value on some paths and `None` by a bare `return` on others"
    if not items:
        return
    return items[0]


def checked(x):
    if x:
        return 1
    raise ValueError(x)


def explicit(x):
    if x:
        return 1
    return None


def branches(x):
    if x:
        return 1
    else:
        return 2


def exits(x):
    if x:
        return 1
    sys.exit(1)
"#,
    );
}
