mod common;

use common::{example, example_in_package};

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

/// A handle of `database/sql` declared in another file of the package, as a store whose
/// field `db *sql.DB` is in one file and its methods in another.
#[test]
fn rows_error_unchecked_on_handles_of_the_package() {
    example_in_package(
        "rows-error-unchecked",
        "sql:db,pool,tx",
        r#"package p

// The field `db` is declared in another file.
func (s *Store) names() ([]string, error) {
	rows, err := s.db.Query("SELECT name FROM users") // want "`rows.Next` is looped over but `rows.Err()` is never checked"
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

// A value of another type that only shares a method name.
func (s *Store) other() {
	rows, err := s.index.Query("SELECT name FROM users")
	if err != nil {
		return
	}
	for rows.Next() {
	}
}
"#,
    );
}

/// Without handles in the package and without the import, nothing is known.
#[test]
fn rows_error_unchecked_without_handles() {
    example_in_package(
        "rows-error-unchecked",
        "sql:",
        r#"package p

// The field `db` is declared in another file.
func (s *Store) names() ([]string, error) {
	rows, err := s.db.Query("SELECT name FROM users")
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

// A value of another type that only shares a method name.
func (s *Store) other() {
	rows, err := s.index.Query("SELECT name FROM users")
	if err != nil {
		return
	}
	for rows.Next() {
	}
}
"#,
    );
}

/// A single `Scan` that reads the first line, as a client reading the first line of an
/// error body, loops over nothing; a loop that breaks on `Scan` does.
#[test]
fn rows_error_unchecked_outside_loops() {
    example(
        "rows-error-unchecked",
        r#"package p

import (
	"bufio"
	"io"
)

func first(r io.Reader) string {
	sc := bufio.NewScanner(r)
	if sc.Scan() {
		return sc.Text()
	}
	return ""
}

func all(r io.Reader) []string {
	sc := bufio.NewScanner(r) // want "`sc.Scan` is looped over but `sc.Err()` is never checked"
	var out []string
	for {
		if !sc.Scan() {
			break
		}
		out = append(out, sc.Text())
	}
	return out
}
"#,
    );
}
