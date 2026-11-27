mod common;

use common::example;

#[test]
fn recursive_string_method() {
    example(
        "recursive-string-method",
        r#"package p

import "fmt"

type status int

func (s status) String() string {
	return fmt.Sprintf("status %v", s) // want "formatting `s` here calls `String` again, without end"
}

type code int

func (c code) String() string {
	return fmt.Sprintf("code %d", int(c))
}

type failure struct{ msg string }

func (f *failure) Error() string {
	return fmt.Sprint(f) // want "formatting `f` here calls `Error` again, without end"
}

type node struct{ id int }

func (n node) String() string { return fmt.Sprintf("%#v", n) }

type plain struct{ n int }

func (p plain) String() string { return fmt.Sprintf("%d", p.n) }
"#,
    );
}
