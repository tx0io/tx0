mod common;

use common::example;

#[test]
fn context_field() {
    example(
        "context-field",
        r#"package p

import "context"

type worker struct {
	ctx  context.Context // want "a context is kept in a struct field instead of being passed to each call"
	name string
}

type options struct {
	context.Context // want "a context is kept in a struct field instead of being passed to each call"
}

func (w *worker) run(ctx context.Context) {}
"#,
    );
}
