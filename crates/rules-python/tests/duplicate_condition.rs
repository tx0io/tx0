mod common;

use common::example;

#[test]
fn duplicate_condition() {
    example(
        "duplicate-condition",
        r#"
def f(kind, n, items):
    if kind == "a":
        n = 1
    elif kind == "b":
        n = 2
    elif kind == "a":  # want "is tested earlier in this chain, so this branch never runs"
        n = 3
    if n > 0 and items:
        pass
    elif (n > 0 and items):  # want "`n > 0 and items` is tested earlier"
        pass
    if n:
        pass
    elif items[0]:
        pass
    elif n:  # want "`n` is tested earlier"
        pass
    if items.pop():
        pass
    elif items.pop():
        pass
    if n:
        pass
    elif (n := n - 1):
        pass
    elif n:
        pass
    if 0:
        pass
    elif 0:
        pass
    if n:
        pass
    else:
        if n:
            pass
    return n
"#,
    );
}
