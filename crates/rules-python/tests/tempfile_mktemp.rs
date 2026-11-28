mod common;

use common::example;

#[test]
fn tempfile_mktemp() {
    example(
        "tempfile-mktemp",
        r#"
import tempfile
from tempfile import mktemp


def scratch():
    a = tempfile.mktemp()  # want "`tempfile.mktemp` returns a name that another process can take before it is used"
    b = mktemp(suffix=".txt")  # want "`tempfile.mktemp` returns a name"
    c = tempfile.mkstemp()
    return a, b, c
"#,
    );
}
