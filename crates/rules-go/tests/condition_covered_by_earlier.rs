mod common;

use common::example;

#[test]
fn condition_covered_by_earlier() {
    example(
        "condition-covered-by-earlier",
        r#"package p

func f(n, limit int, strict, quiet bool, items []int) int {
	if n > limit {
		return 1
	} else if n > limit && strict { // want "this branch needs `n > limit`, which was false for the chain to get here"
		return 2
	}
	if strict || quiet {
		return 3
	} else if len(items) > 0 && quiet { // want "this branch needs `quiet`, which was false for the chain to get here"
		return 4
	}
	if n == 1 {
		return 5
	} else if n == 2 && strict {
		return 6
	}
	if check(n) {
		return 7
	} else if check(n) && strict {
		return 8
	}
	if strict {
		return 9
	} else if strict {
		return 10
	}
	return 0
}

func check(n int) bool { return n > 0 }
"#,
    );
}
