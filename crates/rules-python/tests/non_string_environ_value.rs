mod common;

use common::example;

#[test]
fn non_string_environ_value() {
    example(
        "non-string-environ-value",
        r#"
import os
from os import environ


def configure():
    os.environ["WORKERS"] = 4  # want "`os.environ` only holds strings, so assigning `4` raises `TypeError`"
    environ["DEBUG"] = True  # want "assigning `True` raises `TypeError`"
    os.environ["WORKERS"] = "4"
    settings = {}
    settings["WORKERS"] = 4
    return settings
"#,
    );
}
