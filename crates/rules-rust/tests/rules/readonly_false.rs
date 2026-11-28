use crate::common::example;

#[test]
fn set_readonly_false() {
    example(
        "set-readonly-false",
        r#"
fn f(perms: &mut std::fs::Permissions) {
    perms.set_readonly(false); // want "`set_readonly(false)` makes the file writable for all users"
    perms.set_readonly(true);
}
"#,
    );
}
