mod common;

use common::example;

#[test]
fn invalid_escape() {
    example(
        "invalid-escape",
        r#"
import re

PATTERN = re.compile("\d+\.\d+")  # want "`\d` is not an escape sequence, which Python warns about"
PATH = "C:\temp\new"
RAW = r"\d+"
BYTES = b"\q"  # want "`\q` is not an escape sequence"
UNICODE = "\N{BULLET} \u00e9 \x41 \101"
FORMATTED = f"{RAW}\s"  # want "`\s` is not an escape sequence"
"#,
    );
}
