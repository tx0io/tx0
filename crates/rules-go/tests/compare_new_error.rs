mod common;

use common::example;

#[test]
fn compare_new_error() {
    example(
        "compare-new-error",
        r#"package p

import (
	"errors"
	"fmt"
	e "errors"
)

var errNotFound = errors.New("not found")

func f(err error) bool {
	if err == errors.New("not found") { // want "this comparison is always false: `errors.New` makes a new error"
		return true
	}
	if fmt.Errorf("x: %d", 1) != err { // want "this comparison is always true: `fmt.Errorf` makes a new error"
		return true
	}
	if err == (e.New("x")) { // want "always false"
		return true
	}
	if err == errNotFound || errors.Is(err, errNotFound) {
		return true
	}
	if err.Error() == errors.New("x").Error() {
		return true
	}
	{
		errors := fake{}
		return err == errors.New("x")
	}
}

type fake struct{}

func (fake) New(string) error { return nil }
"#,
    );
}
