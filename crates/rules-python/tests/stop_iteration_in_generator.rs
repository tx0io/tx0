mod common;

use common::example;

#[test]
fn stop_iteration_in_generator() {
    example(
        "stop-iteration-in-generator",
        r#"
def numbers(limit):
    n = 0
    while True:
        if n >= limit:
            raise StopIteration  # want "`StopIteration` raised in a generator becomes `RuntimeError`"
        yield n
        n += 1


def first(items):
    for item in items:
        return item
    raise StopIteration()


def pairs(items):
    def inner():
        raise StopIteration
    yield from items
    return inner
"#,
    );
}
