mod common;

use common::example;

#[test]
fn deprecated_api() {
    example(
        "deprecated-api",
        r#"
import imp  # want "the module `imp` was removed in Python 3.12"
import logging
from distutils.core import setup  # want "the module `distutils` was removed in Python 3.12"

try:
    import cgi
except ImportError:
    cgi = None


class Test:
    def test_it(self):
        self.assertEquals(1, 1)  # want "`assertEquals` was removed in Python 3.12; use `assertEqual`"
        self.assertEqual(1, 1)


def run(log):
    logging.warn("old")  # want "`logging.warn` was removed in Python 3.13; use `logging.warning`"
    log.warning("new")
    return imp, setup
"#,
    );
}
