mod common;

use common::example;

#[test]
fn complex_condition() {
    example(
        "complex-condition",
        r#"package p

func f(a, b, c, d, e, g bool) bool {
	if a && b || c && !d || e && g { // want "this condition chains 5 `&&` and `||` operators, more than 4"
		return true
	}
	return a && (b || c) && d
}
"#,
    );
}
