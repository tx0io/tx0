mod common;

use common::example;

#[test]
fn operator_raises_not_implemented() {
    example(
        "operator-raises-not-implemented",
        r#"
class Money:
    def __eq__(self, other):
        raise NotImplementedError  # want "`__eq__` raises `NotImplementedError`; returning `NotImplemented` lets the other operand try"

    def __add__(self, other):
        if not isinstance(other, Money):
            raise NotImplementedError("money only")  # want "`__add__` raises `NotImplementedError`"
        return self

    def convert(self):
        raise NotImplementedError

    def __lt__(self, other):
        return NotImplemented
"#,
    );
}
