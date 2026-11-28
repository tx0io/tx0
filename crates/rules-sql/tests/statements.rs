//! Statements that change data: assignments, inserts, updates and deletes.

mod common;

use common::example;
use tx0_sql::Dialect;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        Dialect::PlSql,
        r#"
BEGIN
  v_total := v_total; -- want "`v_total` is assigned its own value"
  v_total := v_total + 1;
  UPDATE t SET a = a WHERE id = 1; -- want "`a` is assigned its own value"
END;
/
"#,
    );
    example(
        "self-assignment",
        Dialect::MySql,
        "INSERT INTO t (id) VALUES (1) ON DUPLICATE KEY UPDATE id = id;\n",
    );
}

#[test]
fn duplicate_set_column() {
    example(
        "duplicate-set-column",
        Dialect::Ansi,
        r#"
UPDATE t SET a = 1, b = 2, a = 3 WHERE id = 1; -- want "`a` is assigned more than once in this `SET`"
UPDATE t SET a = 1, b = 2 WHERE id = 1;
"#,
    );
}

#[test]
fn duplicate_insert_column() {
    example(
        "duplicate-insert-column",
        Dialect::Ansi,
        r#"
INSERT INTO t (a, b, a) VALUES (1, 2, 3); -- want "column `a` is listed twice"
INSERT INTO t (a, b) VALUES (1, 2);
"#,
    );
}

#[test]
fn insert_value_count() {
    example(
        "insert-value-count",
        Dialect::Ansi,
        r#"
INSERT INTO t (a, b) VALUES (1, 2, 3); -- want "this row has 3 values for 2 columns"
INSERT INTO t (a, b) VALUES (1, 2), (3, 4);
INSERT INTO t VALUES (1, 2, 3);
"#,
    );
}

#[test]
fn values_row_length() {
    example(
        "values-row-length",
        Dialect::Ansi,
        r#"
INSERT INTO t VALUES (1, 2), (3); -- want "this row has 1 values, the first has 2"
INSERT INTO t VALUES (1, 2), (3, 4);
"#,
    );
}

#[test]
fn update_and_delete_without_where() {
    example(
        "update-without-where",
        Dialect::Ansi,
        r#"
UPDATE accounts SET balance = 0; -- want "this `UPDATE` has no `WHERE` and changes every row"
UPDATE accounts SET balance = 0 WHERE id = 1;
"#,
    );
    example(
        "delete-without-where",
        Dialect::TSql,
        r#"
DELETE FROM accounts -- want "this `DELETE` has no `WHERE` and removes every row"
DELETE FROM #staging
DELETE FROM @rows
DELETE FROM accounts WHERE id = 1
"#,
    );
}
