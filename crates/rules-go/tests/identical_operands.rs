mod common;

use common::example;

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"package p

import "math/rand"

func g(a, b bool, x, y float64, n int) {
	if a && a { // want "both operands of `&&` are `a`"
	}
	if a || (a) { // want "both operands of `||` are `a`"
	}
	if x != x {
	}
	if x == x {
	}
	_ = x - x
	_ = x / x
	_ = 8 / 8
	_ = 1 < 1
	_ = n % n // want "both operands of `%` are `n`"
	_ = rand.Int() - rand.Int()
	_ = x - y
	_ = n + n
	_ = n | n
	if x < x { // want "both operands of `<` are `x`"
	}
	_ = b
}
"#,
    );
}
