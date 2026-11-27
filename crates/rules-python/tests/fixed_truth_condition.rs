mod common;

use common::example;

#[test]
fn fixed_truth_condition() {
    example(
        "fixed-truth-condition",
        r#"
def run(flag, items):
    if 'debug':  # want "the condition `'debug'` has the same truth value every time"
        return 1
    elif []:  # want "the condition `[]` has the same truth value every time"
        return 2
    if True or flag:
        return 3
    if 0:
        return 4
    value = 1 if (5,) else 2  # want "the condition `(5,)` has the same truth value every time"
    while True:
        break
    return value if items else None
"#,
    );
}
