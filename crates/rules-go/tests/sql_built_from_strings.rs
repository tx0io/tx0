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

/// Handles of sqlx: their own methods, in a file that imports sqlx and on a field declared
/// in another file of the package, as shiori and listmonk keep them.
#[test]
fn sql_built_from_strings_on_handles_of_sqlx() {
    example(
        "sql-built-from-strings",
        r#"package p

import (
	"context"
	"fmt"

	"github.com/jmoiron/sqlx"
)

func f(ctx context.Context, db *sqlx.DB, tx *sqlx.Tx, order string) error {
	var names []string
	if err := db.SelectContext(ctx, &names, fmt.Sprintf("SELECT name FROM tags ORDER BY %s", order)); err != nil { // want "this SQL statement is built from strings at run time"
		return err
	}
	q := "UPDATE tags SET name = '" + order + "'"
	tx.MustExec(q) // want "this SQL statement is built from strings at run time"
	_, err := db.NamedExec("INSERT INTO tags (name) VALUES (:name)", map[string]any{"name": order})
	return err
}
"#,
    );
    example_in_package(
        "sql-built-from-strings",
        "sql:reader,writer",
        r#"package p

import (
	"context"
	"fmt"
)

func (d *Store) search(ctx context.Context, order string) error {
	var ids []int
	query := fmt.Sprintf("SELECT id FROM bookmarks ORDER BY %s", order)
	if err := d.reader.SelectContext(ctx, &ids, query); err != nil { // want "this SQL statement is built from strings at run time"
		return err
	}
	if err := d.reader.Get(&ids, "SELECT id FROM bookmarks WHERE id = ?", order); err != nil {
		return err
	}
	_, err := d.writer.ExecContext(ctx, "DELETE FROM bookmarks WHERE url = '"+order+"'") // want "this SQL statement is built from strings at run time"
	d.cache.Get(&ids, fmt.Sprintf("SELECT %s", order))
	return err
}
"#,
    );
}
