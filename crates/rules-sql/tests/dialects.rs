//! Rules about one dialect's features, settings and pitfalls.

mod common;

use common::{example, fixed};
use tx0_diagnostics::Applicability;
use tx0_sql::Dialect;

#[test]
fn ansi_nulls_off() {
    example(
        "ansi-nulls-off",
        Dialect::TSql,
        "SET ANSI_NULLS OFF -- want \"`ANSI_NULLS OFF` is deprecated\"\nGO\nSET ANSI_NULLS ON\nGO\n",
    );
}

#[test]
fn missing_nocount() {
    example(
        "missing-nocount",
        Dialect::TSql,
        r#"
CREATE PROCEDURE dbo.a AS -- want "`a` does not `SET NOCOUNT ON`"
BEGIN
    SELECT 1
END
GO
CREATE PROCEDURE dbo.b AS
BEGIN
    SET NOCOUNT ON;
    SELECT 1
END
GO
"#,
    );
}

#[test]
fn identity_global() {
    example(
        "identity-global",
        Dialect::TSql,
        "INSERT INTO t (a) VALUES (1)\nSELECT @@IDENTITY -- want \"`@@IDENTITY` may return an identity made by a trigger\"\n",
    );
    assert_eq!(
        fixed("identity-global", Dialect::TSql, "SELECT @@IDENTITY\n"),
        ("SELECT SCOPE_IDENTITY()\n".to_owned(), vec![Applicability::Unsafe])
    );
}

#[test]
fn system_procedure_prefix() {
    example(
        "system-procedure-prefix",
        Dialect::TSql,
        "CREATE PROCEDURE dbo.sp_GetUsers AS -- want \"`sp_GetUsers` is looked up among the system procedures first\"\nSELECT 1\nGO\n",
    );
}

#[test]
fn nolock_hint() {
    example(
        "nolock-hint",
        Dialect::TSql,
        r#"
SELECT * FROM t WITH (NOLOCK) -- want "this reads uncommitted rows"
SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED -- want "this reads uncommitted rows"
SELECT * FROM t WITH (UPDLOCK)
"#,
    );
}

#[test]
fn legacy_outer_join() {
    example(
        "legacy-outer-join",
        Dialect::TSql,
        "SELECT * FROM a, b WHERE a.id *= b.id -- want \"`*=` is an outer join syntax\"\nSELECT * FROM a LEFT JOIN b ON a.id = b.id\n",
    );
}

#[test]
fn deprecated_large_type() {
    example(
        "deprecated-large-type",
        Dialect::TSql,
        "CREATE TABLE t (id INT PRIMARY KEY, body TEXT, data VARBINARY(MAX)) -- want \"`text` is deprecated\"\n",
    );
}

#[test]
fn string_type_without_length() {
    example(
        "string-type-without-length",
        Dialect::TSql,
        r#"
DECLARE @name VARCHAR -- want "`varchar` without a length holds 1 character"
SELECT CAST(id AS NVARCHAR) FROM t -- want "`nvarchar` without a length"
DECLARE @ok VARCHAR(20)
"#,
    );
}

#[test]
fn rownum() {
    example(
        "rownum-before-order",
        Dialect::PlSql,
        r#"
SELECT * FROM emp WHERE ROWNUM <= 10 ORDER BY sal DESC; -- want "`ROWNUM` is assigned before the rows are sorted"
SELECT * FROM (SELECT * FROM emp ORDER BY sal DESC) WHERE ROWNUM <= 10;
"#,
    );
    example(
        "rownum-never-matches",
        Dialect::PlSql,
        r#"
SELECT * FROM emp WHERE ROWNUM > 5; -- want "`ROWNUM` starts at 1"
SELECT * FROM emp WHERE ROWNUM = 1;
"#,
    );
}

#[test]
fn char_variable() {
    example(
        "char-variable",
        Dialect::PlSql,
        "DECLARE\n  v CHAR(10); -- want \"use `VARCHAR2` rather than `CHAR`\"\n  w VARCHAR2(10);\nBEGIN\n  v := w;\nEND;\n/\n",
    );
}

#[test]
fn trigger_single_row() {
    example(
        "trigger-single-row",
        Dialect::TSql,
        r#"
CREATE TRIGGER trg ON t AFTER INSERT AS
BEGIN
    DECLARE @id INT
    SELECT @id = id FROM inserted -- want "this keeps the value of one of them"
    INSERT INTO log (id) SELECT id FROM inserted
END
"#,
    );
}

#[test]
fn tsql_session_settings() {
    example(
        "set-rowcount",
        Dialect::TSql,
        "SET ROWCOUNT 10 -- want \"`SET ROWCOUNT` affects every following statement\"\nSET ROWCOUNT 0\n",
    );
    example(
        "string-literal-alias",
        Dialect::TSql,
        "SELECT total AS 'Total' FROM t -- want \"a string literal as an alias\"\nSELECT total AS [Total] FROM t\n",
    );
    example(
        "error-variable-check",
        Dialect::TSql,
        "UPDATE t SET a = 1\nIF @@ERROR <> 0 -- want \"`@@ERROR` covers only the previous statement\"\n    PRINT 'x'\n",
    );
    example(
        "waitfor-delay",
        Dialect::TSql,
        "WAITFOR DELAY '00:00:05' -- want \"this waits while holding\"\n",
    );
}

#[test]
fn bulk_collect_without_limit() {
    example(
        "bulk-collect-without-limit",
        Dialect::PlSql,
        r#"
DECLARE
  CURSOR c IS SELECT id FROM t;
  TYPE ids IS TABLE OF NUMBER;
  v ids;
BEGIN
  OPEN c;
  FETCH c BULK COLLECT INTO v; -- want "this loads every row of the cursor into memory"
  FETCH c BULK COLLECT INTO v LIMIT 100;
  CLOSE c;
END;
/
"#,
    );
}

#[test]
fn postgres_index_and_types() {
    example(
        "blocking-index-creation",
        Dialect::Postgres,
        r#"
CREATE INDEX orders_user ON orders (user_id); -- want "this blocks writes to the table"
CREATE INDEX CONCURRENTLY orders_state ON orders (state);
CREATE TABLE fresh (id int);
CREATE INDEX fresh_id ON fresh (id);
"#,
    );
    example(
        "postgres-type-choice",
        Dialect::Postgres,
        r#"
CREATE TABLE t (
    price money, -- want "`money` depends on the locale"
    code char(4), -- want "`char(n)` pads with blanks"
    created timestamp, -- want "`timestamp` stores no time zone"
    updated timestamptz,
    label varchar(10)
);
"#,
    );
}

#[test]
fn tsql_terminators() {
    example(
        "merge-without-terminator",
        Dialect::TSql,
        "MERGE t USING s ON t.id = s.id WHEN MATCHED THEN DELETE -- want \"SQL Server requires `MERGE` to end with `;`\"\nGO\nMERGE t USING s ON t.id = s.id WHEN MATCHED THEN DELETE;\n",
    );
    example(
        "unterminated-before-with",
        Dialect::TSql,
        r#"
SELECT 1
WITH c AS (SELECT 1 AS x) SELECT x FROM c -- want "the statement before `WITH` must end with `;`"
SELECT 2;
WITH d AS (SELECT 1 AS x) SELECT x FROM d
"#,
    );
}

#[test]
fn tsql_cursors_and_views() {
    example(
        "global-cursor",
        Dialect::TSql,
        "DECLARE c CURSOR FOR SELECT id FROM t -- want \"this cursor is global to the session\"\nDECLARE d CURSOR LOCAL FAST_FORWARD FOR SELECT id FROM t\n",
    );
    example(
        "top-percent-order",
        Dialect::TSql,
        "CREATE VIEW v AS SELECT TOP 100 PERCENT id FROM t ORDER BY id -- want \"the view's order is ignored\"\nGO\n",
    );
    example(
        "isnumeric-function",
        Dialect::TSql,
        "SELECT ISNUMERIC(code) FROM t -- want \"`ISNUMERIC` accepts values\"\n",
    );
    example(
        "unicode-literal-without-prefix",
        Dialect::TSql,
        "INSERT INTO t (name) VALUES ('Zürich') -- want \"characters outside the code page are lost\"\nINSERT INTO t (name) VALUES (N'Zürich')\n",
    );
}

#[test]
fn tsql_errors_and_calls() {
    example(
        "unguarded-rollback",
        Dialect::TSql,
        r#"
BEGIN TRY
    UPDATE t SET a = 1
END TRY
BEGIN CATCH
    ROLLBACK -- want "this fails when no transaction is open"
END CATCH
BEGIN TRY
    UPDATE t SET a = 1
END TRY
BEGIN CATCH
    IF @@TRANCOUNT > 0 ROLLBACK
END CATCH
"#,
    );
    example(
        "executesql-non-unicode",
        Dialect::TSql,
        "EXEC sp_executesql 'SELECT 1' -- want \"`sp_executesql` needs an `nvarchar` statement\"\nEXEC sp_executesql N'SELECT 1'\n",
    );
    example(
        "legacy-raiserror",
        Dialect::TSql,
        "RAISERROR 50001 'failed' -- want \"this form of `RAISERROR` no longer compiles\"\nRAISERROR ('failed', 16, 1)\n",
    );
    example(
        "schema-unqualified-procedure-call",
        Dialect::TSql,
        "EXEC usp_DoWork -- want \"call the procedure with its schema\"\nEXEC dbo.usp_DoWork\nEXEC sp_help\n",
    );
    example(
        "cross-database-reference",
        Dialect::TSql,
        "SELECT * FROM OtherDb.dbo.orders -- want \"a name with its database\"\nSELECT * FROM dbo.orders\n",
    );
    example(
        "trigger-returns-results",
        Dialect::TSql,
        r#"
CREATE TRIGGER trg ON t AFTER INSERT AS
BEGIN
    SELECT * FROM inserted -- want "this returns rows from a trigger"
    INSERT INTO log (id) SELECT id FROM inserted
END
"#,
    );
}

#[test]
fn mysql_settings() {
    example(
        "mysql-utf8-charset",
        Dialect::MySql,
        "CREATE TABLE t (name VARCHAR(10) CHARACTER SET utf8) DEFAULT CHARSET=utf8mb4; -- want \"`utf8` in MySQL holds only three bytes\"\n",
    );
    example(
        "mysql-storage-engine",
        Dialect::MySql,
        "CREATE TABLE t (id INT PRIMARY KEY) ENGINE=MyISAM; -- want \"MyISAM has no transactions\"\n",
    );
    example(
        "mysql-display-width",
        Dialect::MySql,
        "CREATE TABLE t (id INT(11) PRIMARY KEY, flag TINYINT(1)); -- want \"the number in parentheses is a display width\"\n",
    );
    example(
        "limit-without-order-in-change",
        Dialect::MySql,
        "DELETE FROM jobs WHERE done = 1 LIMIT 100; -- want \"the rows changed are arbitrary\"\nDELETE FROM jobs WHERE done = 1 ORDER BY id LIMIT 100;\n",
    );
    example(
        "foreign-keys-disabled",
        Dialect::MySql,
        "SET FOREIGN_KEY_CHECKS = 0; -- want \"rows that break foreign keys\"\n",
    );
    example(
        "enum-column",
        Dialect::MySql,
        "CREATE TABLE t (id INT PRIMARY KEY, state ENUM('a', 'b')); -- want \"an `ENUM` keeps its values\"\n",
    );
}

#[test]
fn sqlite_autoincrement() {
    example(
        "sqlite-autoincrement",
        Dialect::Sqlite,
        "CREATE TABLE t (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT); -- want \"`AUTOINCREMENT` is rarely needed\"\n",
    );
}

#[test]
fn oracle_conversions_and_queries() {
    example(
        "conversion-without-format",
        Dialect::PlSql,
        "SELECT TO_DATE('01/02/2024') FROM dual; -- want \"`to_date` without a format mask\"\nSELECT TO_DATE('2024-02-01', 'YYYY-MM-DD') FROM dual;\n",
    );
    example(
        "select-without-from-oracle",
        Dialect::PlSql,
        "SELECT 1; -- want \"Oracle before 23 needs `FROM DUAL`\"\nSELECT 1 FROM dual;\n",
    );
    example(
        "console-output",
        Dialect::PlSql,
        "CREATE OR REPLACE PROCEDURE p IS\nBEGIN\n  dbms_output.put_line('x'); -- want \"output to `DBMS_OUTPUT` is lost\"\nEND p;\n/\n",
    );
}

#[test]
fn postgres_format_and_raise() {
    example(
        "format-argument-count",
        Dialect::Postgres,
        r#"
SELECT format('%s and %s', 'a'); -- want "2 placeholders but 1 arguments"
SELECT format('%s and %s', 'a', 'b');
DO $$ BEGIN RAISE NOTICE 'x = %, y = %', 1; END $$; -- want "the message has 2 placeholders but 1 arguments follow"
"#,
    );
}

#[test]
fn string_addition() {
    example(
        "string-addition",
        Dialect::MySql,
        "SELECT 'a' + 'b'; -- want \"`+` adds numbers here\"\nSELECT '1' + 2;\n",
    );
    example("string-addition", Dialect::TSql, "SELECT 'a' + 'b'\n");
}
