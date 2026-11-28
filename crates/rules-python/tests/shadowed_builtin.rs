mod common;

use common::example;

#[test]
fn shadowed_builtin() {
    example(
        "shadowed-builtin",
        r#"
import json as list  # want "`list` hides the builtin of the same name in this scope"


def collect(items, id):
    filter = [x for x in items if x]  # want "`filter` hides the builtin of the same name"
    return filter, id


class Model:
    type = "model"
    id = 0


def input():  # want "`input` hides the builtin"
    return 1
"#,
    );
}
