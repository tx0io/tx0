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
	if ok { // want "every branch of this `if` chain does the same"
		n = 1
	} else if n > 2 {
		n = 1
	} else {
		n = 1
	}
	if v := g(n); v > 0 { // want "every branch"
		n = v
	} else if v > 1 {
		n = v
	} else {
		n = v
	}
	if v := g(n); v > 0 {
		n = v
	} else if v := g(2); v > 1 {
		n = v
	} else {
		n = v
	}
	return n
}

func g(n int) int { return n }
"#,
    );
}

#[test]
fn switches_are_left_alone() {
    example(
        "identical-branches",
        r"package p

func f(n int) int {
	switch n {
	case 1:
		n = g(n)
	case 2, 3:
		n = g(n)
	default:
		n = g(n)
	}
	switch n {
	case 1:
		n = g(n)
	case 2:
		n = g(n)
	}
	switch n {
	case 1:
		n = g(n)
	default:
		n = g(1)
	}
	switch n {
	case 1:
		n = g(n)
		fallthrough
	default:
		n = g(n)
		fallthrough
	case 2:
		n = g(n)
		fallthrough
	}
	switch n {
	case 1:
	default:
	}
	var x any = n
	switch v := x.(type) {
	case int:
		g(v.(int))
	default:
		g(v.(int))
	}
	return n
}

func g(n int) int { return n }
",
    );
}
