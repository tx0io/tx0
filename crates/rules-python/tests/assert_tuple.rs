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
    assert (x, 422)  # want "this assertion never fails"
"#,
    );
}

#[test]
fn fixes_remove_the_parentheses() {
    let text = "assert (x > 0, \"x must be positive\")\n";
    let expected = "assert x > 0, \"x must be positive\"\n";
    assert_eq!(fixed("assert-tuple", text), (expected.to_owned(), vec![Applicability::Unsafe]));
    // Without a space after `assert`, the fix must add one.
    let text = "assert(len(retries) == 4, \"msg\")\n";
    let expected = "assert len(retries) == 4, \"msg\"\n";
    assert_eq!(fixed("assert-tuple", text), (expected.to_owned(), vec![Applicability::Unsafe]));
    // A tuple over several lines keeps the line breaks inside parentheses.
    let text = "def f(retries):\n    assert (\n        len(retries)\n        == 4,\n        \"retried \"\n        \"four times\",\n    )\n";
    let expected =
        "def f(retries):\n    assert (len(retries)\n        == 4), (\"retried \"\n        \"four times\")\n";
    assert_eq!(fixed("assert-tuple", text), (expected.to_owned(), vec![Applicability::Unsafe]));
    let text = "def f(x):\n    assert (\n        x > 0,\n        \"positive\",\n    )\n";
    let expected = "def f(x):\n    assert x > 0, \"positive\"\n";
    assert_eq!(fixed("assert-tuple", text), (expected.to_owned(), vec![Applicability::Unsafe]));
}

#[test]
fn no_fix_guesses_a_comparison() {
    let rule = common::rule("assert-tuple");
    let report = tx0_rule::testing::run(
        &tx0_python_rules::pack_with(Vec::new()),
        rule.as_ref(),
        "assert (status, 422)\n",
    );
    assert_eq!(report.findings.len(), 1);
    assert!(report.findings[0].fix.is_none());
    assert!(
        report.findings[0].notes[0].ends_with("to compare, write `==`"),
        "{:?}",
        report.findings[0].notes
    );
}
