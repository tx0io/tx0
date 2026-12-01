mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn needless_pass() {
    example(
        "needless-pass",
        r#"
def run(x):
    if x:
        x.go()
        pass  # want "this `pass` does nothing next to the other statements of the block"
    else:
        pass


class Empty:
    """A docstring."""

    pass  # want "this `pass` does nothing"
"#,
    );
}

#[test]
fn fixes_needless_pass() {
    let before = "def f(x):\n    x()\n    pass\n    pass  # later\n";
    let after = "def f(x):\n    x()\n    # later\n";
    assert_eq!(fixed("needless-pass", before), (after.to_owned(), vec![Applicability::Unsafe; 2]));
}
