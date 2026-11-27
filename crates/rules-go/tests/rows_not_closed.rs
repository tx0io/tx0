mod common;

use common::example;

#[test]
fn rows_not_closed() {
    example(
        "rows-not-closed",
        r#"package p

import "database/sql"

func names(db *sql.DB) ([]string, error) {
	rows, err := db.Query("SELECT name FROM users") // want "the rows `rows` from `Query` are never closed"
	if err != nil {
		return nil, err
	}
	var out []string
	for rows.Next() {
		var name string
		if err := rows.Scan(&name); err != nil {
			return nil, err
		}
		out = append(out, name)
	}
	return out, rows.Err()
}

func count(db *sql.DB) (int, error) {
	rows, err := db.Query("SELECT 1")
	if err != nil {
		return 0, err
	}
	defer rows.Close()
	n := 0
	for rows.Next() {
		n++
	}
	return n, rows.Err()
}

func query(db *sql.DB) (*sql.Rows, error) {
	rows, err := db.Query("SELECT 1")
	return rows, err
}
"#,
    );
}
