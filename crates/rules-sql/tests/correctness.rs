//! More queries whose result is not what they say.

mod common;

use common::example;
use tx0_sql::Dialect;

#[test]
fn identical_function_arguments() {
    example(
        "identical-function-arguments",
        Dialect::Ansi,
        "SELECT NULLIF(a, a) FROM t; -- want \"`NULLIF` of an expression and itself is always NULL\"\nSELECT COALESCE(a, b) FROM t;\n",
    );
}

#[test]
fn division_by_zero() {
    example(
        "division-by-zero",
        Dialect::Ansi,
        "SELECT a / 0 FROM t; -- want \"division by zero\"\nSELECT a / 2 FROM t;\n",
    );
}

#[test]
fn null_test_on_not_null_column() {
    example(
        "null-test-on-not-null-column",
        Dialect::Ansi,
        "CREATE TABLE t (id INT PRIMARY KEY, name TEXT NOT NULL, note TEXT);\nSELECT id FROM t WHERE name IS NULL; -- want \"`name` is declared `NOT NULL`\"\nSELECT id FROM t WHERE note IS NULL;\n",
    );
}

#[test]
fn subquery_column_count() {
    example(
        "subquery-column-count",
        Dialect::Ansi,
        "SELECT id FROM t WHERE a IN (SELECT x, y FROM u); -- want \"this subquery returns 2 columns\"\nSELECT id FROM t WHERE (a, b) IN (SELECT x, y FROM u);\n",
    );
}

#[test]
fn insert_select_column_count() {
    example(
        "insert-select-column-count",
        Dialect::Ansi,
        "INSERT INTO t (a, b) SELECT x FROM u; -- want \"the query returns 1 columns for 2 listed columns\"\nINSERT INTO t (a, b) SELECT x, y FROM u;\n",
    );
}

#[test]
fn duplicate_select_alias() {
    example(
        "duplicate-select-alias",
        Dialect::Ansi,
        "SELECT a AS x, b AS x FROM t; -- want \"`x` already names another column\"\n",
    );
}

#[test]
fn join_condition_one_sided() {
    example(
        "join-condition-one-sided",
        Dialect::Ansi,
        "SELECT 1 FROM a JOIN b ON a.x = a.y; -- want \"this condition does not mention `b`\"\nSELECT 1 FROM a JOIN b ON a.x = b.y;\n",
    );
}

#[test]
fn in_subquery_outer_column() {
    example(
        "in-subquery-outer-column",
        Dialect::Ansi,
        "SELECT 1 FROM orders o WHERE o.id IN (SELECT o.id FROM payments p); -- want \"`o` is a table of the outer query\"\nSELECT 1 FROM orders o WHERE o.id IN (SELECT p.order_id FROM payments p);\n",
    );
}

#[test]
fn aggregate_without_group_by() {
    example(
        "aggregate-without-group-by",
        Dialect::Postgres,
        "SELECT name, COUNT(*) FROM t; -- want \"`name` is not aggregated\"\nSELECT COUNT(*) FROM t;\n",
    );
}

#[test]
fn group_by_nonaggregated() {
    example(
        "group-by-nonaggregated",
        Dialect::Ansi,
        "SELECT dept, name, COUNT(*) FROM emp GROUP BY dept; -- want \"`name` is neither grouped nor aggregated\"\nSELECT dept, COUNT(*) FROM emp GROUP BY dept;\n",
    );
}

#[test]
fn unknown_table_reference() {
    example(
        "unknown-table-reference",
        Dialect::Ansi,
        "SELECT o.id FROM orders ord; -- want \"`o` is not a table or alias of this query\"\nSELECT ord.id FROM orders ord;\nSELECT orders.id FROM orders;\n",
    );
}

#[test]
fn case_when_null() {
    example(
        "case-when-null",
        Dialect::Ansi,
        "SELECT CASE a WHEN NULL THEN 'none' ELSE 'some' END FROM t; -- want \"`WHEN NULL` compares with `=`\"\nSELECT CASE WHEN a IS NULL THEN 'none' ELSE 'some' END FROM t;\n",
    );
}

#[test]
fn ambiguous_date_literal() {
    example(
        "ambiguous-date-literal",
        Dialect::TSql,
        "SELECT id FROM t WHERE created > '01/02/2024' -- want \"this date reads differently\"\nSELECT id FROM t WHERE created > '2024-02-01'\n",
    );
}
