mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn negated_equality() {
    example(
        "negated-equality",
        r#"package p

func f(a, b int, s string) bool {
	if !(a == b) { // want "this can be written as `a != b`"
		return true
	}
	return !(s != "x") || !(a < b) // want "this can be written as `s == "
}
"#,
    );
}

#[test]
fn fixes_use_the_opposite_operator() {
    let text = "package p\n\nfunc f(a, b int) bool { return !(a == b) }\n";
    let after = "package p\n\nfunc f(a, b int) bool { return a != b }\n";
    assert_eq!(fixed("negated-equality", text), (after.to_owned(), vec![Applicability::Unsafe]));
}
