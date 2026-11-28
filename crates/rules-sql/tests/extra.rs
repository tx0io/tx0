//! More rules over schemas, loops and style.

mod common;

use common::{example, findings_with};
use tx0_sql::Dialect;

#[test]
fn insert_select_star() {
    example(
        "insert-select-star",
        Dialect::Ansi,
        "INSERT INTO archive SELECT * FROM orders; -- want \"`*` copies columns by position\"\n",
    );
}

#[test]
fn global_temp_table() {
    example(
        "global-temp-table",
        Dialect::TSql,
        "SELECT id INTO ##shared FROM t -- want \"`##shared` is shared by every session\"\nSELECT id INTO #mine FROM t\n",
    );
}

#[test]
fn redundant_alias() {
    example(
        "redundant-alias",
        Dialect::Ansi,
        "SELECT users.id FROM users users; -- want \"the alias repeats the table name\"\n",
    );
}

#[test]
fn multiple_statements_per_line() {
    example(
        "multiple-statements-per-line",
        Dialect::Ansi,
        "SELECT 1; SELECT 2; -- want \"another statement starts on the same line\"\nSELECT 3;\n",
    );
}

#[test]
fn statement_without_terminator() {
    let found =
        findings_with("statement-without-terminator", Dialect::TSql, &[], "SELECT 1;\nSELECT 2\nSELECT 3\n");
    assert_eq!(found, ["2 statements do not end with `;`, the first here"]);
}

#[test]
fn cursor_loop() {
    example(
        "cursor-loop",
        Dialect::PlSql,
        r#"
BEGIN
  FOR r IN (SELECT id FROM t) LOOP -- want "this changes rows one at a time"
    UPDATE t SET done = 1 WHERE id = r.id;
  END LOOP;
END;
/
"#,
    );
}

#[test]
fn unread_variable() {
    example(
        "unread-variable",
        Dialect::TSql,
        r#"
CREATE PROCEDURE p AS
BEGIN
    DECLARE @total INT; -- want "`@total` is assigned but never read"
    DECLARE @used INT;
    SET @total = 1;
    SET @used = 2;
    SELECT @used;
END
"#,
    );
}

#[test]
fn ambiguous_column() {
    example(
        "ambiguous-column",
        Dialect::Ansi,
        r#"
CREATE TABLE orders (id INT PRIMARY KEY, customer_id INT);
CREATE TABLE customers (id INT PRIMARY KEY, name TEXT);
SELECT id FROM orders JOIN customers ON customers.id = orders.customer_id; -- want "`id` exists in 2 tables of this query"
SELECT name FROM orders JOIN customers ON customers.id = orders.customer_id;
"#,
    );
}

#[test]
fn implicit_conversion() {
    example(
        "implicit-conversion",
        Dialect::MySql,
        r#"
CREATE TABLE t (id INT PRIMARY KEY, code VARCHAR(10));
SELECT id FROM t WHERE code = 42; -- want "`code` is `varchar` but is compared with a literal of another type"
SELECT id FROM t WHERE code = '42';
SELECT id FROM t WHERE id = '42';
"#,
    );
}

#[test]
fn uncorrelated_exists() {
    example(
        "uncorrelated-exists",
        Dialect::Ansi,
        r#"
SELECT o.id FROM orders o WHERE EXISTS (SELECT 1 FROM payments p WHERE p.state = 'x'); -- want "this `EXISTS` does not refer to the outer query"
SELECT o.id FROM orders o WHERE EXISTS (SELECT 1 FROM payments p WHERE p.order_id = o.id);
"#,
    );
}

#[test]
fn rewrite_rule() {
    example(
        "rewrite-rule",
        Dialect::Postgres,
        "CREATE RULE r AS ON INSERT TO t DO INSTEAD NOTHING; -- want \"a rewrite rule\"\n",
    );
}
