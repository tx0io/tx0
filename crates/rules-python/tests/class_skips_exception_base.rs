mod common;

use common::example;

#[test]
fn class_skips_exception_base() {
    example(
        "class-skips-exception-base",
        r#"
class ConfigError(BaseException):  # want "`ConfigError` derives from `BaseException`, so `except Exception` does not catch it"
    pass


class ParseError(Exception):
    pass


class Shutdown(KeyboardInterrupt):
    pass
"#,
    );
}
