mod common;

use common::example;

#[test]
fn dunder_all_entry() {
    example(
        "dunder-all-entry",
        r#"
from .helpers import helper

__all__ = [
    "load",
    "dump",
    "helper",
    "missing",  # want "`__all__` lists `missing`, which this module does not define"
    Loader,  # want "`Loader` in `__all__` is not a string, so `import *` raises `TypeError`"
]


def load():
    pass


def dump():
    pass


class Loader:
    pass


__all__ += ["Loader", "gone"]  # want "`__all__` lists `gone`"
"#,
    );
}
