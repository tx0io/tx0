mod common;

use common::example;

#[test]
fn duplicate_condition() {
    example(
        "duplicate-condition",
        r#"package p

func f(n int, s []int, ok bool, m map[string]int, k string) int {
	if n < 0 {
		return -1
	} else if n == 0 {
		return 0
	} else if n < 0 { // want "`n < 0` is tested earlier in this chain"
		return 1
	}
	if ok {
	} else if !ok {
	} else if (ok) { // want "`ok` is tested earlier"
	}
	if s[0] > 2 {
	} else if s[1] == 1 {
	} else if s[0] > 2 { // want "`s[0] > 2` is tested earlier"
	}
	if m[k] > 0 {
	} else if m[k] > 0 { // want "`m[k] > 0` is tested earlier"
	}
	if len(s) > 2 {
	} else if len(s) > 2 { // want "`len(s) > 2` is tested earlier"
	}
	if size(s) > 2 {
	} else if size(s) > 2 {
	}
	if n > 1 {
	} else if next() {
	} else if n > 1 {
	}
	if n > 1 {
	} else if n = g(); n > 1 {
	}
	if v := g(); v > 1 {
	} else if v > 1 { // want "`v > 1` is tested earlier"
	}
	if n > 1 {
		if n > 1 {
		}
	} else {
		if n > 1 {
		}
	}
	if n > 1 {
	}
	if n > 1 {
	}
	return n
}

func next() bool { return false }

func size(s []int) int { return len(s) }

func g() int { return 0 }
"#,
    );
}
