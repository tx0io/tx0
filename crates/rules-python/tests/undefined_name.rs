mod common;

use common::example;

#[test]
fn undefined_name() {
    example(
        "undefined-name",
        r#"
import os


def run(path):
    result = os.path.join(path, "x")
    return reslt  # want "`reslt` is not defined anywhere in this file, so this raises `NameError`"


def other():
    return __file__, len(run(1)), missing_name  # want "`missing_name` is not defined anywhere"
"#,
    );
}

#[test]
fn undefined_name_in_annotations_and_noqa() {
    example(
        "undefined-name",
        r#"
from __future__ import annotations


def run(line: Line, *rest: Extra, **options: Options) -> List[Line]:
    count: Counter = 0
    total = helper(count)  # want "`helper` is not defined anywhere"
    value = template_value  # noqa: F821
    other = second_value  # noqa: E501  # want "`second_value` is not defined anywhere"
    return [line, rest, options, total, value, other]


def default(arg: int = fallback):  # want "`fallback` is not defined anywhere"
    return arg
"#,
    );
}

#[test]
fn undefined_name_for_type_checkers() {
    example(
        "undefined-name",
        r#"
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    T = TypeVar("T")
else:
    U = TypeVar("U")  # want "`TypeVar` is not defined anywhere"
"#,
    );
}
