mod common;

use common::example;

#[test]
fn yield_without_finally() {
    example(
        "yield-without-finally",
        r#"
from contextlib import contextmanager


@contextmanager
def opened(path):
    handle = open(path)
    yield handle  # want "the code after this `yield` does not run when the `with` block raises"
    handle.close()


@contextmanager
def safe(path):
    handle = open(path)
    try:
        yield handle
    finally:
        handle.close()


@contextmanager
def nothing_after():
    yield 1
"#,
    );
}
