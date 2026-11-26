mod common;

use common::example;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"package p

type S struct{ name string }

func (s *S) set(name string) {
	name = name // want "`name` is assigned to itself"
	s.name = s.name // want "`s.name` is assigned to itself"
	s.name = name
	a, b := 1, 2
	a, b = b, a
	a, b = a, 3 // want "`a` is assigned to itself"
	_ = _
	x := []int{}
	x[f()] = x[f()]
	x = append(x, 1)
	y := 0
	y += y
	_, _, _ = a, b, y
}

func f() int { return 0 }
"#,
    );
}
