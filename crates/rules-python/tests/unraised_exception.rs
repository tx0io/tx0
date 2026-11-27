mod common;

use common::example;

#[test]
fn unraised_exception() {
    example(
        "unraised-exception",
        r#"
class AppError(Exception):
    pass


class NotFound(AppError):
    pass


def register(cls):
    return cls


@register
class Decorated(Exception):
    pass


class Plain:
    pass


def check(n, log):
    if n < 0:
        ValueError("negative")  # want "this `ValueError` is created but not raised"
    if n == 0:
        NotFound(n)  # want "this `NotFound` is created but not raised"
    if n == 1:
        (KeyboardInterrupt())  # want "this `KeyboardInterrupt` is created but not raised"
    if n == 2:
        raise ValueError("raised")
    error = TypeError("kept")
    log(RuntimeError("passed on"))
    Decorated()
    Plain()
    with log:
        ValueError(1, 2, invalid=3)
    try:
        ValueError(invalid=3)
    except TypeError:
        pass
    return error


def shadowed(n):
    ValueError = print
    ValueError(n)
"#,
    );
}
