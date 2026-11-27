mod common;

use common::example;

#[test]
fn task_comment() {
    example(
        "task-comment",
        r#"package p

// TODO: retry on timeouts. // want "`TODO` marks work still to be done"
func f() {}

// FIXME(ole) the cache is never cleared // want "`FIXME` marks work still to be done"
func g() {}

// Describes TODOS and a todo list.
func h() {}
"#,
    );
}
