mod common;

use common::example;

#[test]
fn impossible_sign_check() {
    example(
        "impossible-sign-check",
        r#"package p

func f(s []int, n uint, m int) bool {
	if len(s) < 0 { // want "`len(s)` is never negative, so this is always false"
		return false
	}
	if 0 <= cap(s) { // want "`cap(s)` is never negative, so this is always true"
		return true
	}
	if n < 0 { // want "`n` is unsigned, so this is always false"
		return false
	}
	return len(s) > 0 && m >= 0 && n > 0 && len(s) <= 0
}
"#,
    );
}
