mod common;

use common::example;

#[test]
fn redefined_function() {
    example(
        "redefined-function",
        r#"
from typing import overload


def helper():
    return 1


def helper():  # want "the function `helper` is defined again, and the earlier definition is never used"
    return 2


class TestParser:
    def test_empty(self):
        pass

    def test_empty(self):  # want "the function `test_empty` is defined again"
        pass

    @property
    def size(self):
        return 1

    @size.setter
    def size(self, value):
        pass


class Model:
    pass


class Model:  # want "the class `Model` is defined again"
    pass


def used():
    return 1


first = used


def used():
    return 2


def late():
    return 1


def caller():
    return late()


def late():
    return 2


@overload
def parse(x: int) -> int: ...
@overload
def parse(x: str) -> str: ...
def parse(x):
    return x


if first:
    def choice():
        return 1
else:
    def choice():
        return 2


def cell():
    return 1


# %%


def cell():
    return 2
"#,
    );
}
