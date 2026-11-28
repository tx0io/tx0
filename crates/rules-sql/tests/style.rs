//! Style, readability and the size of code.

mod common;

use common::{example, findings_with};
use tx0_sql::Dialect;

#[test]
fn positional_reference() {
    example(
        "positional-reference",
        Dialect::Ansi,
        "SELECT dept, COUNT(*) FROM emp GROUP BY 1; -- want \"a column position\"\nSELECT dept FROM emp ORDER BY 1; -- want \"a column position\"\n",
    );
}

#[test]
fn limit_without_order() {
    example(
        "limit-without-order",
        Dialect::Postgres,
        "SELECT id FROM t LIMIT 10; -- want \"without `ORDER BY` the rows kept are arbitrary\"\nSELECT id FROM t ORDER BY id LIMIT 10;\nSELECT id FROM t LIMIT 1;\n",
    );
}

#[test]
fn comma_join() {
    example(
        "comma-join",
        Dialect::Ansi,
        "SELECT a.id FROM a, b WHERE a.id = b.id; -- want \"tables joined by commas\"\n",
    );
}

#[test]
fn constant_condition() {
    example(
        "constant-condition",
        Dialect::Ansi,
        "SELECT id FROM t WHERE 1 = 1 AND a > 0; -- want \"a comparison of constants\"\n",
    );
}

#[test]
fn single_value_in_list() {
    example(
        "single-value-in-list",
        Dialect::Ansi,
        "SELECT id FROM t WHERE a IN (5); -- want \"an `IN` list with one value\"\n",
    );
}

#[test]
fn like_matches_everything() {
    example(
        "like-matches-everything",
        Dialect::Ansi,
        "SELECT id FROM t WHERE name LIKE '%'; -- want \"`LIKE '%'` matches every value except NULL\"\n",
    );
}

#[test]
fn redundant_boolean_case() {
    example(
        "redundant-boolean-case",
        Dialect::Postgres,
        "SELECT CASE WHEN a > 1 THEN TRUE ELSE FALSE END FROM t; -- want \"this `CASE` gives the value of its condition\"\n",
    );
}

#[test]
fn mixed_and_or() {
    example(
        "mixed-and-or",
        Dialect::Ansi,
        "SELECT id FROM t WHERE a = 1 OR b = 2 AND c = 3; -- want \"`AND` binds tighter\"\nSELECT id FROM t WHERE a = 1 OR (b = 2 AND c = 3);\n",
    );
}

#[test]
fn negations() {
    example(
        "double-negation",
        Dialect::Ansi,
        "SELECT id FROM t WHERE NOT (NOT a); -- want \"a double negation\"\n",
    );
    example(
        "negated-comparison",
        Dialect::Ansi,
        "SELECT id FROM t WHERE NOT (a = b); -- want \"a negated comparison\"\n",
    );
}

#[test]
fn implicit_alias() {
    example(
        "implicit-alias",
        Dialect::Ansi,
        "SELECT price total FROM t; -- want \"an alias without `AS`\"\nSELECT price AS total FROM t;\n",
    );
}

#[test]
fn unqualified_column_in_join() {
    example(
        "unqualified-column-in-join",
        Dialect::Ansi,
        "SELECT name FROM a JOIN b ON a.id = b.id; -- want \"`name` does not say which table it comes from\"\nSELECT a.name FROM a JOIN b ON a.id = b.id;\n",
    );
}

#[test]
fn inconsistent_not_equal() {
    example(
        "inconsistent-not-equal",
        Dialect::Ansi,
        "SELECT id FROM t WHERE a <> 1;\nSELECT id FROM t WHERE a != 1; -- want \"`!=` where the rest of the file writes `<>`\"\n",
    );
}

#[test]
fn keyword_case_mixed() {
    let found = findings_with(
        "keyword-case-mixed",
        Dialect::Ansi,
        &[],
        "SELECT a FROM t;\nSELECT b FROM u;\nselect c from v;\n",
    );
    assert_eq!(found, ["2 keywords differ from the file's upper case, the first here"]);
    assert!(findings_with("keyword-case-mixed", Dialect::Ansi, &[], "select a from t;\n").is_empty());
}

#[test]
fn comments() {
    let found = findings_with(
        "todo-comment",
        Dialect::Ansi,
        &[],
        "-- TODO: add an index\nSELECT 1;\n-- the TODOS table\n",
    );
    assert_eq!(found, ["`TODO` comment: track the work as an issue"]);
    let found = findings_with(
        "commented-out-code",
        Dialect::Ansi,
        &[],
        "-- DELETE FROM t WHERE id = 1;\n-- delete the old rows first;\nSELECT 1;\n",
    );
    assert_eq!(found, ["this comment holds code; remove it and rely on version control"]);
}

#[test]
fn metrics() {
    let routine = "CREATE OR REPLACE PROCEDURE p (a NUMBER, b NUMBER, c NUMBER) IS\nBEGIN\n  IF a > 1 THEN\n    IF b > 1 THEN\n      IF c > 1 THEN\n        RETURN;\n      END IF;\n    END IF;\n  END IF;\n  RETURN;\nEND p;\n/\n";
    assert_eq!(
        findings_with("parameter-count", Dialect::PlSql, &[("max", 2)], routine),
        ["`p` takes 3 parameters, more than 2"]
    );
    assert!(findings_with("parameter-count", Dialect::PlSql, &[], routine).is_empty());
    assert_eq!(
        findings_with("routine-length", Dialect::PlSql, &[("max", 5)], routine),
        ["`p` has 11 lines of code, more than 5"]
    );
    assert_eq!(
        findings_with("nesting-depth", Dialect::PlSql, &[("max", 2)], routine),
        ["control statements are nested more than 2 deep here"]
    );
    assert_eq!(
        findings_with("cyclomatic-complexity", Dialect::PlSql, &[("max", 3)], routine),
        ["`p` has 4 paths, more than 3"]
    );
    assert_eq!(
        findings_with("return-count", Dialect::PlSql, &[("max", 1)], routine),
        ["`p` has 2 `RETURN` statements, more than 1"]
    );
    let condition = "SELECT id FROM t WHERE a = 1 AND b = 2 OR c = 3 AND d = 4;\n";
    assert_eq!(
        findings_with("boolean-expression-complexity", Dialect::Ansi, &[("max", 2)], condition),
        ["this condition has 3 `AND`/`OR` operators, more than 2"]
    );
    assert_eq!(
        findings_with("file-length", Dialect::Ansi, &[("max", 1)], "SELECT 1;\nSELECT 2;\n"),
        ["this file has 2 lines of code, more than 1"]
    );
    assert_eq!(
        findings_with(
            "join-count",
            Dialect::Ansi,
            &[("max", 1)],
            "SELECT 1 FROM a JOIN b ON a.x = b.x JOIN c ON c.x = b.x;\n"
        ),
        ["this query has 2 joins, more than 1"]
    );
    assert_eq!(
        findings_with(
            "subquery-depth",
            Dialect::Ansi,
            &[("max", 1)],
            "SELECT 1 FROM (SELECT 1 FROM (SELECT 1) a) b;\n"
        ),
        ["subqueries are nested more than 1 deep here"]
    );
    assert_eq!(
        findings_with(
            "column-count",
            Dialect::Ansi,
            &[("max", 2)],
            "CREATE TABLE t (a INT, b INT, c INT);\n"
        ),
        ["`t` has 3 columns, more than 2"]
    );
    assert_eq!(
        findings_with(
            "nested-case",
            Dialect::Ansi,
            &[("max", 1)],
            "SELECT CASE WHEN a THEN CASE WHEN b THEN 1 END END FROM t;\n"
        ),
        ["`CASE` expressions are nested more than 1 deep here"]
    );
    assert_eq!(
        findings_with("line-length", Dialect::Ansi, &[("max", 10)], "SELECT 1;\nSELECT a, b, c FROM t;\n"),
        ["this line has 22 characters, more than 10 (1 such lines in the file)"]
    );
}
