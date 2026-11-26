mod common;

use common::example;

#[test]
fn identical_branches() {
    example(
        "identical-branches",
        r#"package p

func f(ok bool, n int) int {
	if ok { // want "both branches of this `if` do the same"
		n = 1
	} else {
		n = 1
	}
	if n > 0 && ok { // want "both branches"
		return g(n)
	} else {
		// The same, but with a comment.
		return g(n)
	}
	if ok {
		n = 1
	} else {
		n = 2
	}
	if ok {
	} else {
	}
	if ok {
		n = 1
	} else if n > 2 {
		n = 2
	} else {
		n = 2
	}
	if ok {
		n = 1
	} else if n > 2 {
		n = 1
	}
	return n
}

func g(n int) int { return n }
"#,
    );
}
