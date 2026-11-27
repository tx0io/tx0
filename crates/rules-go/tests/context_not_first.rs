mod common;

use common::example;

#[test]
fn context_not_first() {
    example(
        "context-not-first",
        r#"package p

import (
	"context"
	"testing"
)

func fetch(url string, ctx context.Context) error { return nil } // want "the context is not the first parameter"

func get(ctx context.Context, url string) error { return nil }

func helper(t *testing.T, ctx context.Context) {}
"#,
    );
}
