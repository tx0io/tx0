mod common;

use common::example;

#[test]
fn open_mode() {
    example(
        "open-mode",
        r#"
import os


def files(path, fd, mode):
    a = open(path, "rw")  # want "`open` refuses the mode `rw`: it needs exactly one of `r`, `w`, `x` and `a`"
    b = open(path, "rbt")  # want "it cannot be both binary and text"
    c = open(path, "rb", encoding="utf-8")  # want "`open` refuses `encoding` with the binary mode `rb`"
    d = os.fdopen(fd, "wq")  # want "`os.fdopen` refuses the mode `wq`: `q` is not a mode character"
    e = open(path, "rU")  # want "the mode `U` was removed"
    f = open(path, "r+b", encoding=None)
    g = open(path, mode)
    h = open(path, "a+", encoding="utf-8")
    return a, b, c, d, e, f, g, h
"#,
    );
}
