mod common;

use common::example;

#[test]
fn condition_covered_by_earlier() {
    example(
        "condition-covered-by-earlier",
        r#"
def describe(value, flag, other):
    if isinstance(value, str):
        return "text"
    elif isinstance(value, str) and value == "":  # want "this branch needs `isinstance(value, str)`, which was false for the chain to get here"
        return "empty"
    if flag or other:
        return 1
    elif value > 3 and other:  # want "this branch needs `other`, which was false for the chain to get here"
        return 2
    if value > 3:
        return 3
    elif value > 3 or flag:
        return 4
    elif flag and value < 0:  # want "this branch needs `flag`, which was false for the chain to get here"
        return 5
    if fetch(value):
        return 6
    elif fetch(value) and flag:
        return 7
    if flag:
        return 8
    elif flag:
        return 9
    if value == 1:
        return 10
    elif value == 2 and flag:
        return 11
"#,
    );
}
