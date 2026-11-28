mod common;

use common::example;

#[test]
fn enum_with_generated_methods() {
    example(
        "enum-with-generated-methods",
        r#"
from dataclasses import dataclass
from enum import Enum, IntEnum


@dataclass
class Color(Enum):  # want "this class derives from `enum.Enum` and is also a dataclass"
    RED = 1


@dataclass(frozen=True)
class Level(IntEnum):  # want "derives from `enum.IntEnum`"
    LOW = 1


class Shade(Enum):
    DARK = 1


@dataclass
class Pixel:
    color: Color
"#,
    );
}
