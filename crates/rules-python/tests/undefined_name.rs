mod common;

use common::example;

#[test]
fn undefined_name() {
    example(
        "undefined-name",
        r#"
import os


def run(path):
    result = os.path.join(path, "x")
    return reslt  # want "`reslt` is not defined anywhere in this file, so this raises `NameError`"


def other():
    return __file__, len(run(1)), missing_name  # want "`missing_name` is not defined anywhere"
"#,
    );
}
