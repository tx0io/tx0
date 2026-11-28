mod common;

use common::example;

#[test]
fn slots_conflict() {
    example(
        "slots-conflict",
        r#"
class Point:
    __slots__ = ("x", "y")
    x = 0  # want "`x` is in `__slots__` and also a class attribute, so defining the class raises `ValueError`"

    def y(self):  # want "`y` is in `__slots__` and also a class attribute"
        return 1


class Fine:
    __slots__ = ["name"]
    other = 1
"#,
    );
}
