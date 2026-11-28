mod common;

use common::example;

#[test]
fn dataclass_mutable_default() {
    example(
        "dataclass-mutable-default",
        r#"
import dataclasses
from dataclasses import dataclass, field
from typing import ClassVar


@dataclass
class Order:
    items: list = []  # want "`dataclasses` refuses the default `[]` and raises `ValueError`"
    tags: dict = dict()  # want "refuses the default `dict()`"
    notes: list = field(default_factory=list)
    registry: ClassVar[list] = []
    count: int = 0


@dataclasses.dataclass(frozen=True)
class Point:
    coords: set = {0}  # want "refuses the default `{0}`"


class Plain:
    items: list = []
"#,
    );
}
