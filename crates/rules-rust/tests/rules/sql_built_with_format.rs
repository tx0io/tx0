use crate::common::example;

#[test]
fn sql_built_with_format() {
    example(
        "sql-built-with-format",
        r#"
fn remove(conn: &Connection, name: &str) {
    conn.execute(&format!("DELETE FROM users WHERE name = '{}'", name), []); // want "the query passed to `execute` is built with `format!`"
    let q = sqlx::query(&format!("select * from t where id = {name}")); // want "`query`"
    conn.execute("DELETE FROM users WHERE name = ?1", [name]);
    conn.execute(&format!("{} rows", 3), []);
}
"#,
    );
}
