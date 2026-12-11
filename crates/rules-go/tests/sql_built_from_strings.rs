mod common;

use common::{example, example_in_package};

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

/// A handle of `database/sql` declared in another file of the package, as a store whose
/// field `db *sql.DB` is in one file and its methods in another.
#[test]
fn sql_built_from_strings_on_handles_of_the_package() {
    example_in_package(
        "sql-built-from-strings",
        "sql:db,pool,tx",
        r#"package p

import (
	"context"
	"fmt"
)

// The fields `db` and `tx` and the variable `pool` are declared in another file.
func (s *Store) find(ctx context.Context, c string) error {
	_, err := s.db.QueryContext(ctx, fmt.Sprintf("SELECT c FROM m WHERE a = '%s'", c)) // want "this SQL statement is built from strings"
	if err != nil {
		return err
	}
	_, err = s.tx.Exec("DELETE FROM m WHERE a = '" + c + "'") // want "this SQL statement is built from strings"
	if err != nil {
		return err
	}
	_, err = pool.Exec("DELETE FROM m WHERE a = '" + c + "'") // want "this SQL statement is built from strings"
	return err
}

func (s *Store) safe(ctx context.Context, c string) error {
	_, err := s.db.QueryContext(ctx, "SELECT c FROM m WHERE a = ?", c)
	return err
}

// A value of another type, a local variable and a package that only share a name.
func (s *Store) other(c string) {
	s.index.Query("SELECT c FROM m WHERE a = '" + c + "'")
	var db Index
	db.Query("SELECT c FROM m WHERE a = '" + c + "'")
}
"#,
    );
}

/// Without handles in the package and without the import, nothing is known.
#[test]
fn sql_built_from_strings_without_handles() {
    example_in_package(
        "sql-built-from-strings",
        "sql:",
        r#"package p

import (
	"context"
	"fmt"
)

// The fields `db` and `tx` and the variable `pool` are declared in another file.
func (s *Store) find(ctx context.Context, c string) error {
	_, err := s.db.QueryContext(ctx, fmt.Sprintf("SELECT c FROM m WHERE a = '%s'", c))
	if err != nil {
		return err
	}
	_, err = s.tx.Exec("DELETE FROM m WHERE a = '" + c + "'")
	if err != nil {
		return err
	}
	_, err = pool.Exec("DELETE FROM m WHERE a = '" + c + "'")
	return err
}

func (s *Store) safe(ctx context.Context, c string) error {
	_, err := s.db.QueryContext(ctx, "SELECT c FROM m WHERE a = ?", c)
	return err
}

// A value of another type, a local variable and a package that only share a name.
func (s *Store) other(c string) {
	s.index.Query("SELECT c FROM m WHERE a = '" + c + "'")
	var db Index
	db.Query("SELECT c FROM m WHERE a = '" + c + "'")
}
"#,
    );
}
