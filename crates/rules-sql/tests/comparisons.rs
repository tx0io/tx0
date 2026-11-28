//! Comparisons, tests and expressions whose result is fixed or not what they say.

mod common;

use common::{example, fixed};
use tx0_diagnostics::Applicability;
use tx0_sql::Dialect;

#[test]
fn null_comparison() {
    example(
        "null-comparison",
        Dialect::Ansi,
        r#"
SELECT id FROM users WHERE deleted_at = NULL; -- want "`= NULL` is never true; use `IS NULL`"
SELECT id FROM users WHERE NULL <> deleted_at; -- want "`<> NULL` is never true; use `IS NOT NULL`"
SELECT id FROM users WHERE deleted_at IS NULL AND name = 'x';
UPDATE users SET deleted_at = NULL WHERE id = 1;
"#,
    );
    example("null-comparison", Dialect::TSql, "SET ANSI_NULLS OFF\nGO\nSELECT 1 FROM t WHERE a = NULL\n");
}

#[test]
fn null_comparison_fix() {
    assert_eq!(
        fixed("null-comparison", Dialect::Ansi, "SELECT 1 FROM t WHERE a != NULL;\n"),
        ("SELECT 1 FROM t WHERE a IS NOT NULL;\n".to_owned(), vec![Applicability::Unsafe])
    );
}

#[test]
fn not_in_null_literal() {
    example(
        "not-in-null-literal",
        Dialect::Postgres,
        r#"
SELECT id FROM t WHERE status NOT IN ('a', NULL); -- want "`NOT IN` with NULL in the list is never true"
SELECT id FROM t WHERE status NOT IN ('a', 'b');
SELECT id FROM t WHERE status IN ('a', NULL);
"#,
    );
}

#[test]
fn in_null_literal() {
    example(
        "in-null-literal",
        Dialect::MySql,
        r#"
SELECT id FROM t WHERE status IN ('a', NULL); -- want "NULL in an `IN` list matches no row"
SELECT id FROM t WHERE status IN ('a', 'b') OR status IS NULL;
"#,
    );
}

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        Dialect::Ansi,
        r#"
SELECT * FROM a JOIN b ON a.id = a.id; -- want "both sides of `=` are the same expression"
SELECT * FROM a WHERE a.x > 0 AND a.x > 0; -- want "both sides of `AND` are the same expression"
SELECT price - price FROM a; -- want "both sides of `-` are the same expression"
SELECT * FROM a JOIN b ON a.id = b.id WHERE 1 = 1;
SELECT * FROM a WHERE random() <> random();
"#,
    );
}

#[test]
fn between_reversed_bounds() {
    example(
        "between-reversed-bounds",
        Dialect::Ansi,
        r#"
SELECT * FROM t WHERE n BETWEEN 10 AND 1; -- want "`BETWEEN 10 AND 1` is never true"
SELECT * FROM t WHERE n BETWEEN -1 AND -5; -- want "`BETWEEN -1 AND -5` is never true"
SELECT * FROM t WHERE n BETWEEN 1 AND 10;
"#,
    );
    example(
        "between-reversed-bounds",
        Dialect::Postgres,
        "SELECT * FROM t WHERE n BETWEEN SYMMETRIC 10 AND 1;\n",
    );
}

#[test]
fn like_without_wildcard() {
    example(
        "like-without-wildcard",
        Dialect::Ansi,
        r#"
SELECT * FROM t WHERE name LIKE 'admin'; -- want "this pattern has no `%` or `_`"
SELECT * FROM t WHERE name LIKE 'adm%';
SELECT * FROM t WHERE name LIKE 'a_c';
SELECT * FROM t WHERE name NOT LIKE 'x!%' ESCAPE '!';
"#,
    );
}

#[test]
fn empty_string_comparison() {
    example(
        "empty-string-comparison",
        Dialect::PlSql,
        r#"
SELECT id FROM t WHERE name = ''; -- want "Oracle reads `''` as NULL"
SELECT id FROM t WHERE name IS NULL;
"#,
    );
    example("empty-string-comparison", Dialect::Postgres, "SELECT id FROM t WHERE name = '';\n");
}

#[test]
fn duplicate_when_branch() {
    example(
        "duplicate-when-branch",
        Dialect::Ansi,
        r#"
SELECT CASE WHEN a = 1 THEN 'x'
            WHEN a = 1 THEN 'y' -- want "this condition was already tested by an earlier branch"
            ELSE 'z' END FROM t;
SELECT CASE kind WHEN 'a' THEN 1 WHEN 'b' THEN 2 END FROM t;
"#,
    );
}

#[test]
fn count_in_exists() {
    example(
        "count-in-exists",
        Dialect::TSql,
        r#"
IF EXISTS (SELECT COUNT(*) FROM orders WHERE customer_id = @id) -- want "this `EXISTS` is always true"
    PRINT 'found'
IF EXISTS (SELECT 1 FROM orders WHERE customer_id = @id)
    PRINT 'found'
IF EXISTS (SELECT COUNT(*) FROM orders GROUP BY customer_id HAVING COUNT(*) > 1)
    PRINT 'dups'
"#,
    );
}

#[test]
fn arithmetic_with_null() {
    example(
        "arithmetic-with-null",
        Dialect::Postgres,
        r#"
SELECT price * NULL FROM t; -- want "`*` with NULL always gives NULL"
SELECT 'a' || NULL; -- want "`||` with NULL always gives NULL"
SELECT price * COALESCE(rate, 1) FROM t;
"#,
    );
    example("arithmetic-with-null", Dialect::PlSql, "SELECT 'a' || NULL FROM dual;\n");
}

#[test]
fn boolean_literal_comparison() {
    example(
        "boolean-literal-comparison",
        Dialect::Postgres,
        r#"
SELECT * FROM t WHERE active = TRUE; -- want "comparing with a boolean literal"
SELECT * FROM t WHERE active;
"#,
    );
}

#[test]
fn case_without_else() {
    example(
        "case-without-else",
        Dialect::Ansi,
        r#"
SELECT CASE WHEN a > 0 THEN 'pos' END FROM t; -- want "this `CASE` has no `ELSE`"
SELECT CASE WHEN a > 0 THEN 'pos' ELSE NULL END FROM t;
"#,
    );
}

#[test]
fn identical_case_results() {
    example(
        "identical-case-results",
        Dialect::Ansi,
        r#"
SELECT CASE WHEN a > 0 THEN 1 WHEN a < 0 THEN 1 ELSE 1 END FROM t; -- want "every branch of this `CASE` gives the same result"
SELECT CASE WHEN a > 0 THEN 1 ELSE 0 END FROM t;
SELECT CASE WHEN a > 0 THEN 1 END FROM t;
"#,
    );
}

#[test]
fn coalesce_arguments() {
    example(
        "coalesce-single-argument",
        Dialect::Ansi,
        r#"
SELECT COALESCE(name) FROM t; -- want "`COALESCE` with one argument returns it unchanged"
SELECT COALESCE(name, '') FROM t;
"#,
    );
    example(
        "coalesce-null-argument",
        Dialect::TSql,
        r#"
SELECT ISNULL(name, NULL) FROM t -- want "NULL as a fallback of `isnull` changes nothing"
SELECT COALESCE(name, nickname, NULL) FROM t -- want "NULL as a fallback of `coalesce` changes nothing"
SELECT COALESCE(NULL, name) FROM t
"#,
    );
}
