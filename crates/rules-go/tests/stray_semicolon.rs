mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn stray_semicolon() {
    example(
        "stray-semicolon",
        r#"package p

func f() int {
	x := 1; // want "this semicolon is inserted by Go anyway"
	for i := 0; i < 3; i++ {
		x++
	}
	y := 2; z := 3
	return x + y + z
}
"#,
    );
}

#[test]
fn fixes_remove_the_semicolon() {
    let text = "package p\n\nfunc f() int {\n\tx := 1;\n\treturn x\n}\n";
    let after = "package p\n\nfunc f() int {\n\tx := 1\n\treturn x\n}\n";
    assert_eq!(fixed("stray-semicolon", text), (after.to_owned(), vec![Applicability::Unsafe]));
}
