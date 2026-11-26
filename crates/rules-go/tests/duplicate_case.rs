mod common;

use common::example;

#[test]
fn duplicate_case() {
    example(
        "duplicate-case",
        r#"package p

import "os"

func f(x, a, b int, s string, v any) int {
	switch x {
	case a, b:
		return 1
	case a: // want "`a` is already a case of this switch"
		return 2
	}
	switch s {
	case os.Args[0], os.Args[1], (os.Args[0]): // want "`os.Args[0]` is already a case"
	}
	switch {
	case x > a:
	case x == b:
	case x > a: // want "`x > a` is already a case"
	case len(s) > 1:
	case len(s) > 1: // want "`len(s) > 1` is already a case"
	}
	switch x {
	case next():
	case a:
	case a:
	}
	switch {
	case a > 0:
		if a > 0 {
		}
	case b > 0:
	}
	switch v.(type) {
	case int:
	case string:
	}
	return 0
}

func next() int { return 0 }
"#,
    );
}
