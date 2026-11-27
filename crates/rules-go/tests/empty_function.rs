mod common;

use common::example;

#[test]
fn empty_function() {
    example(
        "empty-function",
        r#"package p

type store struct{}

func (store) Flush() {} // want "`Flush` has an empty body"

func (store) Close() {
	// Nothing to release: the store keeps no handles.
}

func (store) Len() int { return 0 }
"#,
    );
}
