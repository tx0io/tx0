mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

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

#[test]
fn the_fix_doubles_the_backslash() {
    assert_eq!(
        fixed("invalid-escape", "PATTERN = \"\\d+\\n\"\n"),
        ("PATTERN = \"\\\\d+\\n\"\n".to_owned(), vec![Applicability::Safe])
    );
}
