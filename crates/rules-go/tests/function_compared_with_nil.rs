mod common;

use common::example;

#[test]
fn function_compared_with_nil() {
    example(
        "function-compared-with-nil",
        r#"package p

func handler() error { return nil }

var hook func()

func f() bool {
	if handler != nil { // want "the function `handler` is never nil, so this is always true"
		return true
	}
	if nil == handler { // want "the function `handler` is never nil, so this is always false"
		return false
	}
	return hook != nil || handler() != nil
}
"#,
    );
}
