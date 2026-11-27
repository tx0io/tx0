mod common;

use common::example;

#[test]
fn class_attribute_redefined() {
    example(
        "class-attribute-redefined",
        r#"
class Settings:
    timeout = 10
    retries = 3
    timeout = 30  # want "`timeout` was already assigned in this class body, and that value is never used"
    name: str = "a"
    name: str = "b"  # want "`name` was already assigned"
    __slots__ = ()
    if retries:
        retries = 5
"#,
    );
}
