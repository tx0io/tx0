mod common;

use common::example;

#[test]
fn fromkeys_shared_value() {
    example(
        "fromkeys-shared-value",
        r#"
import contextvars


def build(names):
    a = dict.fromkeys(names, [])  # want "every key of `dict.fromkeys` gets this same `[]`, so a change through one is seen by all"
    b = dict.fromkeys(names, set())  # want "gets this same `set()`"
    c = dict.fromkeys(names, 0)
    d = dict.fromkeys(names)
    return a, b, c, d


current = contextvars.ContextVar("current", default={})  # want "every context of this `ContextVar` gets this same `{}`"
other = contextvars.ContextVar("other", default=None)
"#,
    );
}
