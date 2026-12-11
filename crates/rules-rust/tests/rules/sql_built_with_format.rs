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
    for t in ["users", "posts"] {
        conn.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, i64>(0));
        conn.execute(&format!("DELETE FROM \"{}\"", t), []);
    }
    let marks = vec!["?"; 3].join(", ");
    conn.prepare(&format!("SELECT id FROM docs WHERE id IN ({marks})"));
    conn.execute(&format!("UPDATE {t} SET name = '{name}'", t = "users"), []); // want "`execute`"
    conn.execute(&format!("SELECT * FROM t WHERE a = {}", marks), []); // want "`execute`"
}
"#,
    );
}

#[test]
fn sql_built_with_format_in_a_local() {
    // The usual form: the query is built first, then passed; and diesel's `sql_query`.
    example(
        "sql-built-with-format",
        r#"
async fn export(pool: &PgPool, conn: &mut PgConnection, name: String) {
    let sql = format!("SELECT * FROM t WHERE n = '{}'", name);
    sqlx::query(&sql).fetch_all(pool).await; // want "the query passed to `query` is built with `format!`"
    sqlx::query(sql.as_str()).fetch_all(pool).await; // want "`query`"
    diesel::sql_query(format!("DELETE FROM t WHERE n = '{}'", name)).execute(conn); // want "`sql_query`"
    let table = format!("SELECT count(*) FROM {}", "users");
    sqlx::query(&table).fetch_one(pool).await;
    let mut built = format!("SELECT * FROM t WHERE n = '{name}'");
    built.clear();
    built.push_str("SELECT 1");
    sqlx::query(&built).fetch_one(pool).await;
}
"#,
    );
}
