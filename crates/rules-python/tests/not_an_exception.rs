mod common;

use common::example;

#[test]
fn not_an_exception() {
    example(
        "not-an-exception",
        r#"
def check(value, error):
    if value is None:
        raise "missing value"  # want "is not an exception, so raising it raises `TypeError`"
    if value < 0:
        raise ValueError("negative") from "input"  # want "is not an exception or `None`, so it cannot be a cause"
    if value > 9:
        raise error
    try:
        return 1 / value
    except int:  # want "`int` is not an exception class, so this clause raises `TypeError`"
        return 0
    except (ZeroDivisionError, str()):  # want "`str()` is not an exception class"
        return 0
    except ValueError as exc:
        raise RuntimeError("bad") from None
"#,
    );
}
