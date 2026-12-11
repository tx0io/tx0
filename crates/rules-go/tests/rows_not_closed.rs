mod common;

use common::{example, example_in_package};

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

/// A handle of `database/sql` declared in another file of the package, as a store whose
/// field `db *sql.DB` is in one file and its methods in another.
#[test]
fn rows_not_closed_on_handles_of_the_package() {
    example_in_package(
        "rows-not-closed",
        "sql:db,pool,tx",
        r#"package p

// The field `db` is declared in another file.
func (s *Store) names() ([]string, error) {
	rows, err := s.db.Query("SELECT name FROM users") // want "the rows `rows` from `Query` are never closed"
	if err != nil {
		return nil, err
	}
	var out []string
	for rows.Next() {
		var name string
		_ = rows.Scan(&name)
		out = append(out, name)
	}
	return out, rows.Err()
}

// A value of another type and a local variable that only share a name.
func (s *Store) other() {
	rows, err := s.index.Query("SELECT name FROM users")
	_, _ = rows, err
	var db Index
	more, err := db.Query("SELECT name FROM users")
	_, _ = more, err
}
"#,
    );
}

/// Without handles in the package and without the import, nothing is known.
#[test]
fn rows_not_closed_without_handles() {
    example_in_package(
        "rows-not-closed",
        "sql:",
        r#"package p

// The field `db` is declared in another file.
func (s *Store) names() ([]string, error) {
	rows, err := s.db.Query("SELECT name FROM users")
	if err != nil {
		return nil, err
	}
	var out []string
	for rows.Next() {
		var name string
		_ = rows.Scan(&name)
		out = append(out, name)
	}
	return out, rows.Err()
}

// A value of another type and a local variable that only share a name.
func (s *Store) other() {
	rows, err := s.index.Query("SELECT name FROM users")
	_, _ = rows, err
	var db Index
	more, err := db.Query("SELECT name FROM users")
	_, _ = more, err
}
"#,
    );
}

/// `conn.Query(ctx, q)` is pgx, whose rows close themselves once `Next` has read them all;
/// `Query` of `database/sql` takes the statement first.
#[test]
fn rows_not_closed_leaves_pgx_alone() {
    example(
        "rows-not-closed",
        r#"package p

import (
	"context"
	"database/sql"
)

func pgxRows(ctx context.Context, conn *Conn) int {
	rows, err := conn.Query(context.Background(), "select generate_series(1,$1)", 10)
	if err != nil {
		return 0
	}
	n := 0
	for rows.Next() {
		n++
	}
	other, _ := conn.Query(ctx, "select 1")
	for other.Next() {
	}
	return n
}

func sqlRows(db *sql.DB) {
	rows, err := db.Query("SELECT 1") // want "the rows `rows` from `Query` are never closed"
	if err != nil {
		return
	}
	for rows.Next() {
	}
}
"#,
    );
}
