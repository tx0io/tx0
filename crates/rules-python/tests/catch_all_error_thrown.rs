mod common;

use common::example;

#[test]
fn catch_all_error_thrown() {
    example(
        "catch-all-error-thrown",
        r#"
class Missing(Exception):
    pass


def find(key):
    if key is None:
        raise Exception("no key")  # want "raising `Exception` itself leaves callers no way to catch only this error"
    if key == "":
        raise BaseException  # want "raising `BaseException` itself"
    raise Missing(key)
"#,
    );
}
