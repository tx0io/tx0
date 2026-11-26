mod common;

use common::example;

#[test]
fn lost_cancel() {
    example(
        "lost-cancel",
        r#"package p

import (
	"context"
	stdctx "context"
	"time"
)

var background, _ = context.WithCancel(context.Background()) // want "the cancel function of `context.WithCancel` is discarded"

func work(parent context.Context, d time.Duration) {
	ctx, _ := context.WithTimeout(parent, d) // want "the cancel function of `context.WithTimeout` is discarded"
	ctx, _ = stdctx.WithDeadline(ctx, time.Now()) // want "the cancel function of `stdctx.WithDeadline` is discarded"
	ctx, cancel := context.WithTimeout(ctx, d)
	defer cancel()
	_, _ = context.WithCancel(ctx) // want "discarded"
	_ = context.WithoutCancel(ctx)
	value, _ := lookup(ctx)
	_ = value
	{
		context := fake{}
		ctx, _ := context.WithTimeout(parent, d)
		_ = ctx
	}
}

type fake struct{}

func (fake) WithTimeout(ctx context.Context, d time.Duration) (context.Context, func()) {
	return ctx, func() {}
}

func lookup(ctx context.Context) (string, bool) { return "", false }
"#,
    );
}
