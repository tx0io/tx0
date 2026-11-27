mod common;

use common::example;

#[test]
fn transaction_not_rolled_back() {
    example(
        "transaction-not-rolled-back",
        r#"package p

import "database/sql"

func rename(db *sql.DB, id int, name string) error {
	tx, err := db.Begin() // want "the transaction `tx` is never rolled back"
	if err != nil {
		return err
	}
	if _, err := tx.Exec("UPDATE users SET name = ? WHERE id = ?", name, id); err != nil {
		return err
	}
	return tx.Commit()
}

func remove(db *sql.DB, id int) error {
	tx, err := db.Begin()
	if err != nil {
		return err
	}
	defer tx.Rollback()
	if _, err := tx.Exec("DELETE FROM users WHERE id = ?", id); err != nil {
		return err
	}
	return tx.Commit()
}

func begin(db *sql.DB) (*sql.Tx, error) {
	tx, err := db.Begin()
	return tx, err
}
"#,
    );
}
