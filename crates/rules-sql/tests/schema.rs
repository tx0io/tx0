//! Tables, columns, constraints, views and migrations.

mod common;

use common::example;
use tx0_sql::Dialect;

#[test]
fn table_without_primary_key() {
    example(
        "table-without-primary-key",
        Dialect::Ansi,
        r#"
CREATE TABLE logs (msg VARCHAR(100)); -- want "the table `logs` has no primary key"
CREATE TABLE users (id INT PRIMARY KEY);
CREATE TABLE later (id INT);
ALTER TABLE later ADD CONSTRAINT later_pk PRIMARY KEY (id);
"#,
    );
}

#[test]
fn duplicate_column_definition() {
    example(
        "duplicate-column-definition",
        Dialect::Ansi,
        "CREATE TABLE t (id INT, name TEXT, id INT); -- want \"the column `id` is already defined\"\nCREATE TABLE u (id INT, name TEXT);\n",
    );
}

#[test]
fn not_null_column_without_default() {
    example(
        "not-null-column-without-default",
        Dialect::Postgres,
        r#"
ALTER TABLE users ADD COLUMN age integer NOT NULL; -- want "adding `age` as `NOT NULL` without a default"
ALTER TABLE users ADD COLUMN score integer NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN note text;
"#,
    );
}

#[test]
fn view_select_star() {
    example(
        "view-select-star",
        Dialect::Ansi,
        "CREATE VIEW v AS SELECT * FROM t; -- want \"the view's columns are fixed\"\nCREATE VIEW w AS SELECT id FROM t;\n",
    );
}

#[test]
fn float_for_money() {
    example(
        "float-for-money",
        Dialect::Ansi,
        "CREATE TABLE t (id INT PRIMARY KEY, price FLOAT); -- want \"`price` holds money as `float`\"\n",
    );
}

#[test]
fn drop_without_if_exists() {
    example(
        "drop-without-if-exists",
        Dialect::Postgres,
        "DROP TABLE t; -- want \"this fails if the object does not exist\"\nDROP TABLE IF EXISTS u;\n",
    );
}

#[test]
fn ctes() {
    example(
        "duplicate-cte-name",
        Dialect::Ansi,
        "WITH a AS (SELECT 1 AS x), a AS (SELECT 2 AS x) SELECT x FROM a; -- want \"`a` is already defined in this `WITH`\"\nWITH a AS (SELECT 1 AS x), b AS (SELECT x FROM a) SELECT x FROM b;\n",
    );
    example(
        "unused-cte",
        Dialect::Ansi,
        "WITH a AS (SELECT 1 AS x), b AS (SELECT 2 AS x) SELECT x FROM a; -- want \"`b` is never used\"\n",
    );
}

#[test]
fn cascade_removal() {
    example(
        "cascade-removal",
        Dialect::Postgres,
        "TRUNCATE orders CASCADE; -- want \"`CASCADE` empties every table referencing this one\"\nTRUNCATE orders;\n",
    );
}

#[test]
fn column_drop_or_rename() {
    example(
        "column-drop-or-rename",
        Dialect::Postgres,
        "ALTER TABLE users DROP COLUMN legacy; -- want \"dropping a column breaks code\"\nALTER TABLE users ADD COLUMN n int;\n",
    );
}
