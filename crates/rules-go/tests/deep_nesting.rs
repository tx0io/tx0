mod common;

use common::example;

#[test]
fn deep_nesting() {
    example(
        "deep-nesting",
        r#"package p

func f(xs [][]int, ok bool) int {
	n := 0
	for _, row := range xs {
		for _, x := range row {
			if x > 0 {
				switch x {
				case 1:
					if ok {
						for i := 0; i < x; i++ { // want "this `for` is nested 6 levels deep, more than 5"
							if i > 2 {
								n++
							}
						}
					}
				}
			} else if x < 0 {
				n--
			}
		}
	}
	return n
}
"#,
    );
}
