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


LIMIT = 50


def fixed(cursor, connection, ids, page, name):
    # Identifiers quoted by the database layer, placeholders, numbers and constants.
    table = connection.ops.quote_name(name)
    cursor.execute(f"SELECT * FROM {table} WHERE id = %s", (ids,))
    cursor.execute("SELECT * FROM t WHERE id IN (%s)" % ", ".join(["%s"] * len(ids)), ids)
    cursor.execute("SELECT * FROM t WHERE id IN ({})".format(",".join("?" for _ in ids)), ids)
    cursor.execute("SELECT * FROM t LIMIT %d OFFSET %d" % (LIMIT, page * LIMIT))
    cursor.execute(f"SELECT * FROM t LIMIT {LIMIT}")
    cursor.execute("SELECT * FROM t LIMIT %d" % page)
    quote_name = connection.ops.quote_name
    cursor.execute("SELECT %s FROM %s WHERE %s = %%s" % (quote_name("key"), table, quote_name("key")), [name])
    cursor.execute("SELECT * FROM t WHERE a = '%s' LIMIT %d" % (name, page))  # want "this query is built with `%` formatting"
"#,
    );
}

#[test]
fn sql_built_from_strings_in_text() {
    example(
        "sql-built-from-strings",
        r#"
from sqlalchemy import text
from sqlmodel import text as sqlmodel_text


async def find(session, name, table):
    rows = await session.execute(text(f"SELECT * FROM users WHERE name = '{name}'"))  # want "this query is built with an f-string"
    session.exec(sqlmodel_text("DELETE FROM users WHERE name = '" + name + "'"))  # want "this query is built with concatenation"
    session.execute(text("SELECT * FROM users WHERE name = :name"), {"name": name})
    session.execute(text(f"SELECT count(*) FROM {table}"))
    other.text(f"SELECT * FROM users WHERE name = '{name}'")
    return rows
"#,
    );
}
