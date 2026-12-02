mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn none_comparison() {
    example(
        "none-comparison",
        r#"
def check(value, other):
    if value == None:  # want "compare with `None` using `is` rather than `==`"
        pass
    if None != value:  # want "compare with `None` using `is not` rather than `!=`"
        pass
    if value is None or value is not None or value == other:
        pass


# mealie: `is not None` here would be a plain True, and the query would return every user
def unlocked(session, user_id):
    session.execute(select(User).where(User.locked_at != None))  # noqa: E711
    session.query(User).filter(User.id == user_id, or_(User.group == None, User.admin == True))
    return users.select().where(users.c.deleted_at == None)
"#,
    );
}

#[test]
fn fixes_write_is() {
    let cases = [("x = a == None", "x = a is None"), ("x = None != a", "x = None is not a")];
    for (before, after) in cases {
        let text = format!("{before}\n");
        assert_eq!(
            fixed("none-comparison", &text),
            (format!("{after}\n"), vec![Applicability::Unsafe]),
            "{before}"
        );
    }
}
