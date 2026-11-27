mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn none_comparison() {
    example(
        "none-comparison",
        r#"
def check(value, other):
    if value == None:  # want "compare with `None` using `is` rather than `==`"
        pass
    if None != value:  # want "compare with `None` using `is not` rather than `!=`"
        pass
    if value is None or value is not None or value == other:
        pass
"#,
    );
}

#[test]
fn fixes_write_is() {
    let cases = [("x = a == None", "x = a is None"), ("x = None != a", "x = None is not a")];
    for (before, after) in cases {
        let text = format!("{before}\n");
        assert_eq!(
            fixed("none-comparison", &text),
            (format!("{after}\n"), vec![Applicability::Unsafe]),
            "{before}"
        );
    }
}
