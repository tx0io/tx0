mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn assert_tuple() {
    example(
        "assert-tuple",
        r#"
def check(x, items):
    assert (x > 0, "x must be positive")  # want "this assertion never fails"
    assert (x,)  # want "this assertion never fails"
    assert x > 0, "x must be positive"
    assert (x > 0), "x must be positive"
    assert ()
    assert items == (1, 2)
"#,
    );
}

#[test]
fn fixes_remove_the_parentheses() {
    let text = "assert (x > 0, \"x must be positive\")\n";
    let expected = "assert x > 0, \"x must be positive\"\n";
    assert_eq!(fixed("assert-tuple", text), (expected.to_owned(), vec![Applicability::Unsafe]));
}
