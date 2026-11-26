mod common;

use common::example;

#[test]
fn wrong_loop_direction() {
    example(
        "wrong-loop-direction",
        r#"package p

func f(s []int, n int) {
	for i := len(s) - 1; i >= 0; i++ { // want "`i++` counts up, but `i >= 0` expects `i` to count down"
		s[i] = 0
	}
	for i := 0; i < n; i-- { // want "`i--` counts down, but `i < n` expects `i` to count up"
	}
	for i := 10; 0 < i; i += 2 { // want "`i += 2` counts up, but `0 < i` expects `i` to count down"
	}
	for i := 0; n > i; i -= 1 { // want "`i -= 1` counts down"
	}
	for i := len(s) - 1; i >= 0; i-- {
	}
	for i := 0; i < n; i++ {
	}
	for i := uint(1); i > 0; i++ {
	}
	for i := n - 1; i < n; i-- {
	}
	for i := 0; i < n; i-- {
		i += 2
	}
	for i := 0; i < len(s); i += n {
	}
	for i := 0; i < i+n; i-- {
	}
	for i := 0; i < n && s[i] > 0; i-- {
	}
	var k int
	for k = 0; k < n; k-- {
	}
}
"#,
    );
}
