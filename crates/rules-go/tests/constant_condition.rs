mod common;

use common::example;

#[test]
fn constant_condition() {
    example(
        "constant-condition",
        r#"package p

const debug = false

func f(x int) int {
	if false { // want "this condition is always false, so the branch never runs"
		x++
	}
	if !false { // want "this condition is always true, so the `else` never runs"
		x--
	}
	if debug {
		x *= 2
	}
	return x
}
"#,
    );
}
