mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn parenthesized_condition() {
    example(
        "parenthesized-condition",
        r#"package p

func f(x int) int {
	if (x > 0) { // want "the parentheses around this condition are not needed"
		return 1
	}
	for (x < 10) { // want "the parentheses around this condition are not needed"
		x++
	}
	if (x > 0) && x < 5 {
		return 2
	}
	return x
}
"#,
    );
}

#[test]
fn fixes_remove_the_parentheses() {
    let text = "package p\n\nfunc f(x int) bool {\n\tif (x > 0) {\n\t\treturn true\n\t}\n\treturn false\n}\n";
    let after = "package p\n\nfunc f(x int) bool {\n\tif x > 0 {\n\t\treturn true\n\t}\n\treturn false\n}\n";
    assert_eq!(fixed("parenthesized-condition", text), (after.to_owned(), vec![Applicability::Unsafe]));
}
