mod common;

use common::example;

#[test]
fn identical_branches() {
    example(
        "identical-branches",
        r#"
import sys
from typing import TYPE_CHECKING


def f(ok, n, items):
    if ok:  # want "both branches of this `if` do the same"
        n = g(n)
    else:
        n = g(n)
    if n > 1:  # want "every branch of this `if` chain does the same"
        items.append(n)
    elif n > 0:
        items.append(n)
    else:
        items.append(n)
    if n > 1:
        items.append(n)
    elif n > 0:
        items.append(n)
    if n > 1:
        items.append(n)
    elif n > 0:
        items.append(n)
    else:
        items.append(1)
    if ok:
        n = 1
    else:
        n = 2
    x = n if ok else n  # want "both outcomes of this conditional expression are `n`"
    y = n if ok else n + 1
    if ok:  # want "both branches of this `if` do the same"
        n = g(n)
    else:
        # The same, but with a comment.
        n = g(n)
    if sys.version_info >= (3, 12):
        from os import path
    else:
        from os import path
    if isinstance(items, list):
        n = len(items)
    else:
        n = len(items)
    if TYPE_CHECKING:
        z = 1
    else:
        z = 1
    match n:
        case 1:
            n = g(n)
        case _:
            n = g(n)
    return x, y, z, path


def g(n):
    return n
"#,
    );
}
