mod common;

use common::example;

#[test]
fn sql_built_from_strings() {
    example(
        "sql-built-from-strings",
        r#"
def query(cursor, name, table, ids):
    cursor.execute(f"SELECT * FROM users WHERE name = '{name}'")  # want "this query is built with an f-string"
    cursor.execute("DELETE FROM %s" % table)  # want "this query is built with `%` formatting"
    cursor.execute("select id from t where id in ({})".format(ids))  # want "this query is built with `str.format`"
    cursor.execute("UPDATE t SET a = 1 WHERE b = " + name)  # want "this query is built with concatenation"
    cursor.execute("SELECT * FROM users WHERE name = %s", (name,))
    cursor.execute("SELECT 1 " "FROM t")
    cursor.execute(f"VACUUM {table}")
    cursor.execute("SELECT * FROM t " + "WHERE a = 1")
"#,
    );
}
