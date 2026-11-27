mod common;

use common::example;

#[test]
fn duplicate_base_class() {
    example(
        "duplicate-base-class",
        r#"
class User:
    pass


class Admin(User, User):  # want "`User` is already a base of this class, so defining it raises `TypeError`"
    pass


class Owner(User):
    pass
"#,
    );
}
