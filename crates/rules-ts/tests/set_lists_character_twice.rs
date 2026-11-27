mod common;

use common::example;

#[test]
fn set_lists_character_twice() {
    example(
        "set-lists-character-twice",
        r#"
const a = /[a-zA-Z_a]/; // want "a character class in this pattern contains `a` more than once"
const b = /[.,;.]/; // want "contains `.` more than once"
const c = /[a-z0-9_-]/;
const d = /[A-Za-z]/i;
"#,
    );
}
