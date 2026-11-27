mod common;

use common::example;

#[test]
fn implicit_concatenation() {
    example(
        "implicit-concatenation",
        r#"
def roles(user, log):
    names = ["read", "write" "admin"]  # want "these two strings are joined into one item; a comma may be missing between them"
    log("user", "action" "done")  # want "these two strings are joined into one item"
    message = ("a long message that is split "
               "across two lines")
    single = ["only" "one"]
    return names, message, single, ["x", f"{user}" "y"]  # want "these two strings are joined"
"#,
    );
}
