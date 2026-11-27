mod common;

use common::example;

#[test]
fn nil_context() {
    example(
        "nil-context",
        r#"package p

import (
	"context"
	"time"
)

func f() {
	ctx, cancel := context.WithTimeout(nil, time.Second) // want "`context.WithTimeout` panics with a nil parent"
	defer cancel()
	_ = context.WithValue(nil, key{}, 1) // want "`context.WithValue` panics with a nil parent"
	ctx, cancel = context.WithCancel(ctx)
	defer cancel()
}

type key struct{}
"#,
    );
}
