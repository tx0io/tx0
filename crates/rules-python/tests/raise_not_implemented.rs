mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn raise_not_implemented() {
    example(
        "raise-not-implemented",
        r#"
class Shape:
    def area(self):
        raise NotImplemented  # want "`NotImplemented` is not an exception; raise `NotImplementedError`"

    def perimeter(self):
        raise NotImplemented("subclasses define this")  # want "raise `NotImplementedError`"

    def scale(self, factor):
        raise NotImplementedError

    def __eq__(self, other):
        return NotImplemented


def shadowed(NotImplemented):
    raise NotImplemented
"#,
    );
}

#[test]
fn fixes_raise_the_error() {
    let text = "def f():\n    raise NotImplemented(\"later\")\n";
    let expected = "def f():\n    raise NotImplementedError(\"later\")\n";
    assert_eq!(fixed("raise-not-implemented", text), (expected.to_owned(), vec![Applicability::Unsafe]));
}
