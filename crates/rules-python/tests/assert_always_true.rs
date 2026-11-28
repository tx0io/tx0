mod common;

use common::example;

#[test]
fn assert_always_true() {
    example(
        "assert-always-true",
        r#"
def check(user, items):
    assert "user is logged in"  # want "this assertion tests a non-empty string, which is always true, so it never fails"
    assert [x > 0 for x in items] or True
    assert [user]  # want "this assertion tests a non-empty display, which is always true"
    assert user, "user is logged in"
    assert ""
    assert []
"#,
    );
}
