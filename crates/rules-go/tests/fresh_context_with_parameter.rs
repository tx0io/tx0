mod common;

use common::example;

#[test]
fn fresh_context_with_parameter() {
    example(
        "fresh-context-with-parameter",
        r#"package p

import (
	"context"
	"database/sql"
)

func load(ctx context.Context, db *sql.DB) error {
	_, err := db.QueryContext(context.Background(), "SELECT 1") // want "`context.Background()` ignores the context parameter `ctx`"
	go func() {
		_ = db.PingContext(context.TODO()) // want "`context.TODO()` ignores the context parameter `ctx`"
	}()
	return err
}

func start(db *sql.DB) error {
	return db.PingContext(context.Background())
}

func handler(_ context.Context, db *sql.DB) error {
	return db.PingContext(context.Background())
}
"#,
    );
}
