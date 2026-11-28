mod common;

use common::example;

#[test]
fn length_sign_test() {
    example(
        "length-sign-test",
        r#"
def check(items, n):
    if len(items) < 0:  # want "`len(items) < 0` is always false, since a length is never negative"
        return None
    if 0 <= len(items):  # want "is always true, since a length is never negative"
        return items
    if len(items) > 0 or len(items) == 0 or n < 0:
        return n
"#,
    );
}
