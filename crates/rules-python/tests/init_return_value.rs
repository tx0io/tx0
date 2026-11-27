mod common;

use common::example;

#[test]
fn init_return_value() {
    example(
        "init-return-value",
        r#"
class Point:
    def __init__(self, x, y):
        if x is None:
            return False  # want "`__init__` must return `None`"
        if y is None:
            return x, y  # want "`__init__` must return `None`"
        if x == y:
            return "same"  # want "`__init__` must return `None`"
        if x < 0:
            return
        if y < 0:
            return None
        self.x = x

        def helper():
            return 1

        self.f = lambda: 2
        return super().__init__()


def __init__(self):
    return 1


class Other:
    def setup(self):
        return 1
"#,
    );
}
