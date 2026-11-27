mod common;

use common::example;

#[test]
fn else_after_return() {
    example(
        "else-after-return",
        r#"package p

func f(x int) int {
	if x < 0 {
		return -1
	} else { // want "the `if` branch returns, so this `else` only indents the code in it"
		x++
	}
	if y := x * 2; y > 10 {
		return y
	} else {
		x += y
	}
	if x > 3 {
		x--
	} else {
		x++
	}
	return x
}
"#,
    );
}
