mod common;

use common::example;

#[test]
fn bare_raise_in_finally() {
    example(
        "bare-raise-in-finally",
        r#"
def close(handle):
    try:
        handle.flush()
    finally:
        handle.close()
        raise  # want "this `raise` fails with `RuntimeError` when the `finally` block runs without an exception"


def cleanup(handle):
    try:
        handle.flush()
    finally:
        try:
            handle.close()
        except OSError:
            raise
"#,
    );
}
