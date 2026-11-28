//! Queries that do more work than needed.

mod common;

use common::example;
use tx0_sql::Dialect;

#[test]
fn select_star() {
    example(
        "select-star",
        Dialect::Ansi,
        "SELECT * FROM t; -- want \"`*` selects every column\"\nSELECT id FROM t WHERE EXISTS (SELECT * FROM u WHERE u.id = t.id);\n",
    );
}

#[test]
fn insert_without_columns() {
    example(
        "insert-without-columns",
        Dialect::TSql,
        "INSERT INTO dbo.t VALUES (1, 2) -- want \"without a column list\"\nINSERT INTO #tmp VALUES (1)\nINSERT INTO dbo.t (a, b) VALUES (1, 2)\n",
    );
}

#[test]
fn leading_wildcard_like() {
    example(
        "leading-wildcard-like",
        Dialect::Ansi,
        "SELECT id FROM t WHERE name LIKE '%son'; -- want \"a leading wildcard\"\nSELECT id FROM t WHERE name LIKE 'son%';\n",
    );
}

#[test]
fn function_on_column() {
    example(
        "function-on-column",
        Dialect::Ansi,
        "SELECT id FROM t WHERE UPPER(email) = 'A@B.C'; -- want \"`upper` on the column\"\nSELECT id FROM t WHERE email = UPPER('a@b.c');\n",
    );
}

#[test]
fn count_for_existence() {
    example(
        "count-for-existence",
        Dialect::TSql,
        "IF (SELECT COUNT(*) FROM t WHERE a = 1) > 0 -- want \"counting every row to test for one\"\n    PRINT 'x'\nIF EXISTS (SELECT 1 FROM t WHERE a = 1)\n    PRINT 'x'\n",
    );
}

#[test]
fn distinct_in_subquery() {
    example(
        "distinct-in-subquery",
        Dialect::Ansi,
        "SELECT id FROM t WHERE a IN (SELECT DISTINCT a FROM u); -- want \"`DISTINCT` is not needed\"\n",
    );
}

#[test]
fn random_order() {
    example(
        "random-order",
        Dialect::Postgres,
        "SELECT id FROM t ORDER BY random() LIMIT 1; -- want \"sorting every row by a random value\"\n",
    );
}

#[test]
fn having_without_aggregate() {
    example(
        "having-without-aggregate",
        Dialect::Ansi,
        "SELECT dept FROM emp GROUP BY dept HAVING dept > 10; -- want \"this condition uses no aggregate\"\nSELECT dept FROM emp GROUP BY dept HAVING COUNT(*) > 10;\n",
    );
}

#[test]
fn large_in_list() {
    let list: Vec<String> = (0..201).map(|n| n.to_string()).collect();
    let text = format!(
        "SELECT id FROM t WHERE id IN ({}); -- want \"this `IN` list holds 201 values, more than 200\"\n",
        list.join(", ")
    );
    example("large-in-list", Dialect::Ansi, &text);
}

#[test]
fn distinct_with_group_by() {
    example(
        "distinct-with-group-by",
        Dialect::Ansi,
        "SELECT DISTINCT dept FROM emp GROUP BY dept; -- want \"`DISTINCT` on a grouped query\"\n",
    );
}

#[test]
fn or_in_join_condition() {
    example(
        "or-in-join-condition",
        Dialect::Ansi,
        "SELECT a.id FROM a JOIN b ON a.x = b.x OR a.y = b.y; -- want \"`OR` in a join condition\"\n",
    );
}

#[test]
fn locks_and_hints() {
    example(
        "explicit-table-lock",
        Dialect::Postgres,
        "LOCK TABLE accounts IN EXCLUSIVE MODE; -- want \"this locks the whole table\"\n",
    );
    example(
        "index-hint",
        Dialect::MySql,
        "SELECT id FROM t FORCE INDEX (ix) WHERE a = 1; -- want \"a forced index keeps its plan\"\n",
    );
}
