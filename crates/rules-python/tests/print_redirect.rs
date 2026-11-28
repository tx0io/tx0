mod common;

use common::example;

#[test]
fn print_redirect() {
    example(
        "print-redirect",
        r#"
import sys


def report(message):
    print >> sys.stderr, message  # want "`print >> file` is Python 2; in Python 3 it raises `TypeError`"
    print >>sys.stderr  # want "`print >> file` is Python 2"
    print(message, file=sys.stderr)
"#,
    );
}
