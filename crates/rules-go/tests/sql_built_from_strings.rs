mod common;

use common::example;

#[test]
fn sql_built_from_strings() {
    example(
        "sql-built-from-strings",
        r#"package p

import (
	"context"
	"database/sql"
	"fmt"
)

func f(ctx context.Context, db *sql.DB, name, table string) error {
	if _, err := db.Query("SELECT * FROM users WHERE name = '" + name + "'"); err != nil { // want "this SQL statement is built from strings at run time"
		return err
	}
	q := fmt.Sprintf("DELETE FROM %s WHERE id = 1", table)
	if _, err := db.ExecContext(ctx, fmt.Sprintf("UPDATE users SET name = '%s'", name)); err != nil { // want "this SQL statement is built from strings at run time"
		return err
	}
	if _, err := db.Exec(q); err != nil { // want "this SQL statement is built from strings at run time"
		return err
	}
	_, err := db.Query("SELECT * FROM users WHERE name = ?", name)
	return err
}
"#,
    );
}
