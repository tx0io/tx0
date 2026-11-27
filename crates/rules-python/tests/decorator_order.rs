mod common;

use common::example;

#[test]
fn decorator_order() {
    example(
        "decorator-order",
        r#"
from abc import ABC, abstractmethod


class Base(ABC):
    @classmethod
    @property
    def kind(cls):  # want "`@classmethod` over `@property` no longer makes a class property since Python 3.13"
        return "base"

    @abstractmethod
    @property
    def size(self):  # want "`@abstractmethod` above `@property` raises `AttributeError`; it belongs closest to the function"
        return 0

    @property
    @abstractmethod
    def area(self):
        return 0
"#,
    );
}
