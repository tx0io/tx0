mod common;

use common::example;

#[test]
fn todo_comment() {
    example(
        "todo-comment",
        r#"
def load(path):
    # TODO: cache the result  # want "a `TODO` note marks unfinished work"
    data = open(path).read()
    # FIXME handle encodings  # want "a `FIXME` note marks unfinished work"
    # todos are listed elsewhere
    return data
"#,
    );
}
