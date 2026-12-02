mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn redundant_return() {
    example(
        "redundant-return",
        r#"package p

func reset(m map[string]int) {
	clear(m)
	return // want "this `return` at the end of a function without results does nothing"
}

func early(m map[string]int) {
	if m == nil {
		return
	}
	clear(m)
}

func count(m map[string]int) int {
	n := len(m)
	return n
}
"#,
    );
}

#[test]
fn fixes_remove_the_return() {
    let text = "package p\n\nfunc f(m map[string]int) {\n\tclear(m)\n\treturn\n}\n";
    let after = "package p\n\nfunc f(m map[string]int) {\n\tclear(m)\n\t\n}\n";
    assert_eq!(fixed("redundant-return", text), (after.to_owned(), vec![Applicability::Unsafe]));
}
