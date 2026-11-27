mod common;

use common::example;

#[test]
fn context_key_basic_type() {
    example(
        "context-key-basic-type",
        r#"package p

import "context"

const requestID = "request-id"

type ctxKey string

const typedKey ctxKey = "user"

type userKey struct{}

func f(ctx context.Context) context.Context {
	ctx = context.WithValue(ctx, "user", 1) // want "` has a predeclared type, so other packages can use the same key"
	ctx = context.WithValue(ctx, requestID, "x") // want "the key `requestID` has a predeclared type, so other packages can use the same key"
	ctx = context.WithValue(ctx, typedKey, 2)
	ctx = context.WithValue(ctx, userKey{}, 3)
	return ctx
}
"#,
    );
}
