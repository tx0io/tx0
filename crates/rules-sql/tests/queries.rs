//! Queries, joins and grouping that the database rejects or that lose rows or order.

mod common;

use common::example;
use tx0_sql::Dialect;

#[test]
fn set_operation_column_count() {
    example(
        "set-operation-column-count",
        Dialect::Ansi,
        r#"
SELECT a, b FROM x
UNION
SELECT a FROM y; -- want "this query returns 1 columns, the first returns 2"
SELECT a, b FROM x UNION ALL SELECT a, b FROM y;
SELECT * FROM x UNION SELECT a FROM y;
SELECT 1, 2 UNION VALUES (3, 4);
"#,
    );
}

#[test]
fn order_by_in_subquery() {
    example(
        "order-by-in-subquery",
        Dialect::Postgres,
        r#"
SELECT * FROM (SELECT id FROM t ORDER BY id) s; -- want "this `ORDER BY` has no effect outside the subquery"
SELECT * FROM (SELECT id FROM t ORDER BY id LIMIT 5) s;
SELECT ARRAY(SELECT id FROM t ORDER BY id);
SELECT id FROM t ORDER BY id;
"#,
    );
    example(
        "order-by-in-subquery",
        Dialect::TSql,
        r#"
CREATE VIEW v AS SELECT id FROM t ORDER BY id -- want "this `ORDER BY` has no effect"
GO
SELECT * FROM (SELECT TOP 3 id FROM t ORDER BY id) s
"#,
    );
}

#[test]
fn aggregate_in_where() {
    example(
        "aggregate-in-where",
        Dialect::Ansi,
        r#"
SELECT dept FROM emp WHERE COUNT(*) > 3 GROUP BY dept; -- want "`count` aggregates groups"
SELECT dept FROM emp GROUP BY dept HAVING COUNT(*) > 3;
SELECT dept FROM emp WHERE salary > (SELECT AVG(salary) FROM emp);
"#,
    );
    example("aggregate-in-where", Dialect::Sqlite, "SELECT * FROM t WHERE max(a, b) > 1;\n");
}

#[test]
fn window_function_in_where() {
    example(
        "window-function-in-where",
        Dialect::Ansi,
        r#"
SELECT * FROM t WHERE ROW_NUMBER() OVER (ORDER BY id) = 1; -- want "the window function `row_number` is computed after `WHERE`"
SELECT * FROM (SELECT t.*, ROW_NUMBER() OVER (ORDER BY id) AS rn FROM t) s WHERE rn = 1;
"#,
    );
}

#[test]
fn nested_aggregate() {
    example(
        "nested-aggregate",
        Dialect::Postgres,
        r#"
SELECT SUM(COUNT(*)) FROM t GROUP BY a; -- want "`count` inside `sum` aggregates twice in one query"
SELECT SUM(COUNT(*)) OVER () FROM t GROUP BY a;
SELECT MAX(x) FROM (SELECT COUNT(*) AS x FROM t GROUP BY a) s;
"#,
    );
    example("nested-aggregate", Dialect::PlSql, "SELECT MAX(COUNT(*)) FROM t GROUP BY a;\n");
}

#[test]
fn not_in_nullable_subquery() {
    example(
        "not-in-nullable-subquery",
        Dialect::Postgres,
        r#"
CREATE TABLE managers (id integer PRIMARY KEY, boss_id integer, name text NOT NULL);
SELECT * FROM emp WHERE id NOT IN (SELECT boss_id FROM managers); -- want "`boss_id` may be NULL"
SELECT * FROM emp WHERE id NOT IN (SELECT id FROM managers);
SELECT * FROM emp WHERE name NOT IN (SELECT name FROM managers);
SELECT * FROM emp WHERE id NOT IN (SELECT boss_id FROM managers WHERE boss_id IS NOT NULL);
SELECT * FROM emp WHERE id NOT IN (SELECT boss_id FROM other);
"#,
    );
}

#[test]
fn left_join_filtered_in_where() {
    example(
        "left-join-filtered-in-where",
        Dialect::Ansi,
        r#"
SELECT * FROM orders o
LEFT JOIN payments p ON p.order_id = o.id
WHERE p.status = 'paid'; -- want "this condition on `p` turns the `LEFT JOIN` into an inner join"
SELECT * FROM orders o LEFT JOIN payments p ON p.order_id = o.id AND p.status = 'paid';
SELECT * FROM orders o LEFT JOIN payments p ON p.order_id = o.id WHERE p.id IS NULL;
SELECT * FROM orders o LEFT JOIN payments p ON p.order_id = o.id WHERE o.status = 'open';
SELECT * FROM orders o LEFT JOIN payments p ON p.order_id = o.id WHERE p.status = 'paid' OR p.id IS NULL;
"#,
    );
}

#[test]
fn duplicate_table_alias() {
    example(
        "duplicate-table-alias",
        Dialect::Ansi,
        r#"
SELECT * FROM orders o
JOIN owners o ON o.id = o.owner_id; -- want "`o` already names another table of this `FROM`"
SELECT * FROM orders o JOIN owners w ON w.id = o.owner_id;
SELECT * FROM a JOIN (SELECT * FROM a) b ON a.id = b.id;
"#,
    );
}

#[test]
fn join_without_condition() {
    example(
        "join-without-condition",
        Dialect::Postgres,
        r#"
SELECT * FROM a LEFT JOIN b; -- want "this join has no `ON` or `USING` condition"
SELECT * FROM a CROSS JOIN b;
SELECT * FROM a NATURAL JOIN b;
SELECT * FROM a JOIN b USING (id);
"#,
    );
    example("join-without-condition", Dialect::MySql, "SELECT * FROM a JOIN b;\n");
}
