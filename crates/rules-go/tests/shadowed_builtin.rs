mod common;

use common::example;

#[test]
fn shadowed_builtin() {
    example(
        "shadowed-builtin",
        r#"package p

func f(s []int, copy []int) int { // want "`copy` hides the predeclared `copy`"
	len := 3 // want "`len` hides the predeclared `len`"
	n := len
	n, len = n+1, 4
	return n + cap(s)
}

type box struct{ len int }

func (b box) size() int { return b.len }
"#,
    );
}
