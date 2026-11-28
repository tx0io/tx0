//! Security: dynamic SQL, privileges, credentials and dangerous server features.

mod common;

use common::example;
use tx0_sql::Dialect;

#[test]
fn dynamic_sql_injection() {
    example(
        "dynamic-sql-injection",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE PROCEDURE del (p_name IN VARCHAR2, p_id IN NUMBER) IS
  v_sql VARCHAR2(200);
BEGIN
  EXECUTE IMMEDIATE 'DELETE FROM t WHERE name = ''' || p_name || ''''; -- want "the parameter `p_name` is pasted into dynamic SQL"
  EXECUTE IMMEDIATE 'DELETE FROM t WHERE id = ' || p_id;
  EXECUTE IMMEDIATE 'DELETE FROM t WHERE name = :1' USING p_name;
  v_sql := 'DELETE FROM ' || p_name;
  EXECUTE IMMEDIATE v_sql; -- want "the parameter `p_name` is pasted into dynamic SQL"
  EXECUTE IMMEDIATE 'DELETE FROM ' || DBMS_ASSERT.SIMPLE_SQL_NAME(p_name);
END del;
/
"#,
    );
    example(
        "dynamic-sql-injection",
        Dialect::TSql,
        r#"
CREATE PROCEDURE dbo.find @table NVARCHAR(100), @id INT AS
BEGIN
    DECLARE @sql NVARCHAR(MAX)
    SET @sql = N'SELECT * FROM ' + @table
    EXEC (@sql) -- want "the parameter `@table` is pasted into dynamic SQL"
    SET @sql = N'SELECT * FROM ' + QUOTENAME(@table) + N' WHERE id = ' + CAST(@id AS NVARCHAR(10))
    EXEC sp_executesql @sql
END
"#,
    );
}

#[test]
fn format_unquoted_value() {
    example(
        "format-unquoted-value",
        Dialect::Postgres,
        r#"
CREATE FUNCTION f(name text) RETURNS void AS $$
BEGIN
  EXECUTE format('DELETE FROM t WHERE name = ''%s''', name); -- want "`%s` pastes the value unquoted"
  EXECUTE format('DELETE FROM t WHERE name = %L', name);
END;
$$ LANGUAGE plpgsql;
"#,
    );
}

#[test]
fn exec_string_variable() {
    example(
        "exec-string-variable",
        Dialect::TSql,
        r#"
DECLARE @sql NVARCHAR(100) = N'SELECT 1'
EXEC (@sql) -- want "`EXEC` of a built string cannot take parameters"
EXEC sp_executesql @sql
"#,
    );
}

#[test]
fn grants() {
    example(
        "grant-to-public",
        Dialect::Postgres,
        r#"
GRANT SELECT ON accounts TO PUBLIC; -- want "this grants the privilege to every user"
GRANT SELECT ON accounts TO reporting;
REVOKE ALL ON accounts FROM PUBLIC;
"#,
    );
    example(
        "grant-all-privileges",
        Dialect::MySql,
        "GRANT ALL PRIVILEGES ON db.* TO 'app'@'%'; -- want \"this grants every privilege\"\nGRANT SELECT ON db.* TO 'app'@'%';\n",
    );
    example(
        "grant-with-grant-option",
        Dialect::Ansi,
        "GRANT SELECT ON t TO bob WITH GRANT OPTION; -- want \"the grantee may grant this privilege to others\"\n",
    );
}

#[test]
fn hardcoded_password() {
    example(
        "hardcoded-password",
        Dialect::PlSql,
        r#"
CREATE USER app IDENTIFIED BY secret123; -- want "a password is written into the script"
CREATE USER app2 IDENTIFIED BY &pw;
CREATE USER app3 IDENTIFIED EXTERNALLY;
"#,
    );
    example(
        "hardcoded-password",
        Dialect::TSql,
        "CREATE LOGIN app WITH PASSWORD = 'S3cret!' -- want \"a password is written into the script\"\n",
    );
}

#[test]
fn plaintext_password_column() {
    example(
        "plaintext-password-column",
        Dialect::Ansi,
        r#"
CREATE TABLE users (
    id INT PRIMARY KEY,
    password VARCHAR(100), -- want "the column `password` may hold passwords as typed"
    password_hash VARCHAR(100)
);
"#,
    );
}

#[test]
fn security_definer_search_path() {
    example(
        "security-definer-search-path",
        Dialect::Postgres,
        r#"
CREATE FUNCTION f() RETURNS int -- want "`f` runs with its owner's rights"
    LANGUAGE sql SECURITY DEFINER
    AS 'select 1';
CREATE FUNCTION g() RETURNS int
    LANGUAGE sql SECURITY DEFINER SET search_path = pg_catalog, pg_temp
    AS 'select 1';
"#,
    );
}

#[test]
fn shell_and_server_features() {
    example(
        "shell-command-procedure",
        Dialect::TSql,
        r#"
EXEC xp_cmdshell 'dir c:\' -- want "this runs an operating system command"
EXEC sp_configure 'xp_cmdshell', 1 -- want "this enables operating system commands"
EXEC sp_configure 'xp_cmdshell', 0
"#,
    );
    example(
        "trustworthy-database",
        Dialect::TSql,
        "ALTER DATABASE app SET TRUSTWORTHY ON -- want \"a trustworthy database\"\nALTER DATABASE app SET TRUSTWORTHY OFF\n",
    );
    example(
        "automation-procedure",
        Dialect::TSql,
        "DECLARE @o INT\nEXEC sp_OACreate 'WScript.Shell', @o OUT -- want \"`sp_oacreate` acts on the system\"\n",
    );
    example(
        "ad-hoc-remote-query",
        Dialect::TSql,
        "SELECT * FROM OPENROWSET('SQLNCLI', 'Server=x;Trusted_Connection=yes;', 'SELECT 1') AS r -- want \"an ad hoc connection string\"\n",
    );
}

#[test]
fn weak_hash() {
    example(
        "weak-hash",
        Dialect::TSql,
        r#"
SELECT HASHBYTES('MD5', name) FROM t -- want "MD5 and SHA-1 are too weak"
SELECT HASHBYTES('SHA2_256', name) FROM t
"#,
    );
    example(
        "weak-hash",
        Dialect::Postgres,
        "SELECT md5(password) FROM users; -- want \"MD5 and SHA-1 are too weak\"\n",
    );
}
