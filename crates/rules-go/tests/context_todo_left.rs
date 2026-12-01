mod common;

use common::{example, example_at};

#[test]
fn context_todo_left() {
    example(
        "context-todo-left",
        r#"package store

import "context"

func Load(key string) error {
	return fetch(context.TODO(), key) // want "`context.TODO()` is a placeholder for a context the function does not take yet"
}

func LoadContext(ctx context.Context, key string) error {
	return fetch(context.TODO(), key)
}

func Background(key string) error {
	return fetch(context.Background(), key)
}

func fetch(ctx context.Context, key string) error { return ctx.Err() }
"#,
    );
    example(
        "context-todo-left",
        r#"package main

import "context"

func main() {
	_ = context.TODO()
}
"#,
    );
    example_at(
        "context-todo-left",
        "store_test.go",
        r#"package store

import "context"

func helper() context.Context {
	return context.TODO()
}
"#,
    );
}
