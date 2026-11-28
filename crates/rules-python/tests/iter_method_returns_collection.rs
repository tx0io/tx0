mod common;

use common::example;

#[test]
fn iter_method_returns_collection() {
    example(
        "iter-method-returns-collection",
        r#"
class Pair:
    def __init__(self, a, b):
        self.a, self.b = a, b

    def __iter__(self):
        return [self.a, self.b]  # want "`[self.a, self.b]` is not an iterator, so `iter()` raises `TypeError` on this object"


class Fine:
    def __iter__(self):
        return iter([1, 2])


class Gen:
    def __iter__(self):
        yield 1
        return None
"#,
    );
}
