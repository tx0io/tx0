mod common;

use common::example;

#[test]
fn empty_membership() {
    example(
        "empty-membership",
        r#"
def check(key, value):
    if key in []:  # want "nothing is in `[]`, so this test is always false"
        return 1
    if value not in ():  # want "nothing is in `()`, so this test is always true"
        return 2
    if key in {}:  # want "nothing is in `{}`"
        return 3
    if key in [1] or key in ("a",):
        return 4
"#,
    );
}
