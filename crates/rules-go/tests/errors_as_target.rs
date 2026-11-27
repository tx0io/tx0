mod common;

use common::example;

#[test]
fn errors_as_target() {
    example(
        "errors-as-target",
        r#"package p

import (
	"errors"
	"os"
)

type codeError struct{ code int }

func (codeError) Error() string { return "" }

func f(err error) bool {
	var pathErr *os.PathError
	if errors.As(err, pathErr) { // want "the target `pathErr` of `errors.As` is a nil pointer, so the call panics"
		return true
	}
	if errors.As(err, codeError{}) { // want "the target `codeError{}` of `errors.As` is not a pointer, so the call panics"
		return true
	}
	if errors.As(err, nil) { // want "the target `nil` of `errors.As` is nil, so the call panics"
		return true
	}
	var linkErr *os.LinkError
	var target *codeError
	target = &codeError{}
	return errors.As(err, &linkErr) || errors.As(err, target)
}
"#,
    );
}
