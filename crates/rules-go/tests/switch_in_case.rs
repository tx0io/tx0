mod common;

use common::example;

#[test]
fn switch_in_case() {
    example(
        "switch-in-case",
        r#"package p

func f(a, b int) int {
	switch a {
	case 1:
		switch b { // want "this switch is nested in a case of another switch"
		case 2:
			return 3
		}
	case 2:
		g := func() int {
			switch b {
			case 1:
				return 1
			}
			return 0
		}
		return g()
	}
	return 0
}
"#,
    );
}
