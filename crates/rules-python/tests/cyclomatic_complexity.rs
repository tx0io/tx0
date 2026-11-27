mod common;

use common::example;

#[test]
fn cyclomatic_complexity() {
    example(
        "cyclomatic-complexity",
        r#"
def classify(a, b, c, d, items):  # want "`classify` has a cyclomatic complexity of 21, above the limit of 20"
    if a:
        return 1
    elif b:
        return 2
    elif c or d:
        return 3
    for item in items:
        if item and a:
            continue
        while b:
            b -= 1
    try:
        pass
    except ValueError:
        pass
    except KeyError:
        pass
    values = [x for x in items if x]
    if a and b and c and d or items:
        return values
    return values if a else (c and d or b)


def simple(a):
    if a:
        return 1
    return 0
"#,
    );
}
