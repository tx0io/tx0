mod common;

use common::example;

#[test]
fn rows_error_unchecked() {
    example(
        "rows-error-unchecked",
        r#"package p

import (
	"bufio"
	"database/sql"
	"io"
)

func names(db *sql.DB) ([]string, error) {
	rows, err := db.Query("SELECT name FROM users") // want "`rows.Next` is looped over but `rows.Err()` is never checked"
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	var out []string
	for rows.Next() {
		var name string
		_ = rows.Scan(&name)
		out = append(out, name)
	}
	return out, nil
}

func lines(r io.Reader) []string {
	sc := bufio.NewScanner(r) // want "`sc.Scan` is looped over but `sc.Err()` is never checked"
	var out []string
	for sc.Scan() {
		out = append(out, sc.Text())
	}
	return out
}

func checked(r io.Reader) ([]string, error) {
	sc := bufio.NewScanner(r)
	var out []string
	for sc.Scan() {
		out = append(out, sc.Text())
	}
	return out, sc.Err()
}
"#,
    );
}
