mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn write_only_private_field() {
    example(
        "write-only-private-field",
        r#"
class Cache:
    def __init__(self, size):
        self.__size = size  # want "the private attribute `__size` is assigned but never read"
        self.__items = {}
        self.__name__ = "cache"

    def get(self, key):
        return self.__items.get(key)


class Lookup:
    def __init__(self):
        self.__table = {}

    def find(self, name):
        return getattr(self, "_Lookup__table")
"#,
    );
}

#[test]
fn legacy_union_syntax() {
    example(
        "legacy-union-syntax",
        r#"
from typing import Optional, Union


def find(name: Optional[str]) -> int | str:  # want "`Optional[X]` is written `X | None`"
    value: Union[int, None] = None  # want "`Union[X, Y]` is written `X | Y`"
    options = Optional[int]
    return value or 0
"#,
    );
}

#[test]
fn legacy_typing_generic() {
    example(
        "legacy-typing-generic",
        r#"
import typing
from typing import List


def group(items: List[str]) -> dict[str, int]:  # want "`List` is a deprecated alias of `list`"
    seen: typing.Set[str] = set()  # want "`typing.Set` is a deprecated alias of `set`"
    return {}
"#,
    );
}

#[test]
fn any_annotation() {
    example(
        "any-annotation",
        r#"
from typing import Any


def load(data: Any) -> int:  # want "`Any` turns type checking off for this value"
    return data


def dump(data: int) -> Any:  # want "`Any` turns type checking off for this value"
    return data


def forward(*args: Any, **kwargs: Any) -> None:
    pass
"#,
    );
}

#[test]
fn missing_return_annotation() {
    example(
        "missing-return-annotation",
        r#"
def load(path):  # want "this public function does not say what it returns"
    return path


def save(path) -> None:
    pass


def _helper():
    pass


class Store:
    def __init__(self):
        pass

    def get(self, key):  # want "this public function does not say what it returns"
        return key
"#,
    );
}

#[test]
fn missing_parameter_annotation() {
    example(
        "missing-parameter-annotation",
        r#"
def load(path, mode: str = "r") -> str:  # want "the parameter `path` of this public function has no annotation"
    return path


def save(path: str, data: bytes) -> None:
    pass


class Store:
    def get(self, key: str) -> str:
        return key

    def put(self, key, value: str) -> None:  # want "the parameter `key` of this public function has no annotation"
        pass
"#,
    );
}

#[test]
fn silent_exception_handler() {
    example(
        "silent-exception-handler",
        r#"
def load(path, log):
    try:
        return open(path).read()
    except Exception:  # want "this handler swallows every error without a trace"
        pass
    try:
        return open(path).read()
    except OSError:
        pass
    try:
        return open(path).read()
    except Exception as error:
        log(error)
"#,
    );
}

#[test]
fn eq_without_hash() {
    example(
        "eq-without-hash",
        r#"
class Point:  # want "this class defines `__eq__` without `__hash__`"
    def __eq__(self, other):
        return self.x == other.x


class Hashed:
    def __eq__(self, other):
        return True

    def __hash__(self):
        return 0


class Mutable:
    __hash__ = None

    def __eq__(self, other):
        return True


class Child(Base):
    def __eq__(self, other):
        return True
"#,
    );
}

#[test]
fn incomplete_ordering() {
    example(
        "incomplete-ordering",
        r#"
import functools


class Version:  # want "this class defines only `__lt__` of the four ordering methods"
    def __lt__(self, other):
        return True


@functools.total_ordering
class Ordered:
    def __lt__(self, other):
        return True


class Full:
    def __lt__(self, other):
        return True

    def __le__(self, other):
        return True

    def __gt__(self, other):
        return True

    def __ge__(self, other):
        return True
"#,
    );
}

#[test]
fn environ_copy_still_live() {
    example(
        "environ-copy-still-live",
        r#"
import copy
import os

env = copy.copy(os.environ)  # want "the copy still writes to the real environment"
safe = os.environ.copy()
other = copy.copy(settings.environ)
"#,
    );
}

#[test]
fn zip_without_strict() {
    example(
        "zip-without-strict",
        r#"
def pair(names, values):
    a = list(zip(names, values))  # want "without `strict`, `zip` drops the extra items"
    b = list(zip(names, values, strict=True))
    c = list(zip(names))
    return a, b, c
"#,
    );
}

#[test]
fn explicit_super_arguments() {
    example(
        "explicit-super-arguments",
        r#"
class Child(Base):
    def __init__(self, x):
        super(Child, self).__init__(x)  # want "`super()` finds the class and instance on its own"
        super(Base, self).__init__(x)
        super().__init__(x)
"#,
    );
    assert_eq!(
        fixed("explicit-super-arguments", "class A(B):\n    def f(self):\n        super(A, self).f()\n"),
        ("class A(B):\n    def f(self):\n        super().f()\n".to_owned(), vec![Applicability::Unsafe])
    );
}

#[test]
fn length_test_against_zero() {
    example(
        "length-test-against-zero",
        r#"
def check(items):
    if len(items) == 0:  # want "this tests emptiness through the length; `not x` says the same"
        return 1
    while len(items) > 0:  # want "`x` says the same"
        items.pop()
    count = len(items) == 0
    return 2 if len(items) != 0 else 3  # want "this tests emptiness through the length"
"#,
    );
}

#[test]
fn consecutive_appends() {
    example(
        "consecutive-appends",
        r#"
def build(a, b, c):
    items = []
    items.append(a)  # want "3 `append` calls on `items` in a row"
    items.append(b)
    items.append(c)
    other = []
    other.append(a)
    other.append(b)
    return items, other
"#,
    );
}
