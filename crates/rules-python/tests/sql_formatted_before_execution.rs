mod common;

use common::example;

#[test]
fn sql_formatted_before_execution() {
    example(
        "sql-formatted-before-execution",
        r#"
import pandas as pd
from django.db.models.expressions import RawSQL
from sqlalchemy import text

def find(cursor, session, engine, name, limit):
    query = f"SELECT * FROM users WHERE name = '{name}'"
    cursor.execute(query)  # want "this query was built with an f-string before it is run"
    session.execute(text(f"DELETE FROM users WHERE id = {name}"))
    report = "SELECT * FROM orders WHERE owner = '%s'" % name
    frame = pd.read_sql(report, engine)  # want "this query was built with `%` formatting before it is run"
    safe = "SELECT * FROM users WHERE name = %s"
    cursor.execute(safe, (name,))
    session.execute(text("SELECT * FROM users WHERE name = :name"), {"name": name})
    label = f"user {name}"
    cursor.execute(label)
    changing = f"SELECT * FROM users WHERE id = {limit}"
    changing = "SELECT 1"
    cursor.execute(changing)
    return frame

def names_only(cursor, session, table, schema, lock, offset):
    cursor.execute(text(f"SELECT count(*) FROM {table}"))
    session.execute(text(f"INSERT INTO {schema}.{table} (a) VALUES (:a)"), {"a": 1})
    session.execute(text(f'UPDATE "{table}" SET done = true LIMIT {BATCH_SIZE} OFFSET {int(offset)}'))
    session.execute(text(f"SELECT pg_advisory_lock({int(lock)})"))
    mixed = f"SELECT * FROM {table} WHERE owner = '{offset}'"
    cursor.execute(mixed)  # want "this query was built with an f-string before it is run"
    ranked = RawSQL(f"SELECT rank FROM scores WHERE player = '{offset}'", ())  # want "this query is built with an f-string"
    fine = RawSQL("SELECT rank FROM scores WHERE player = %s", (offset,))
    return ranked, fine
"#,
    );
}

/// Identifiers quoted by `quote_identifier` and lists of them are fixed (sqlite-utils).
#[test]
fn sql_formatted_before_execution_with_quoted_identifiers() {
    example(
        "sql-formatted-before-execution",
        r#"
def quote_identifier(name):
    return '"' + name.replace('"', '""') + '"'


def delete(db, table, pks, pk_values, where):
    wheres = [f"{quote_identifier(pk_name)} = ?" for pk_name in pks]
    sql = "delete from {} where {wheres}".format(quote_identifier(table), wheres=" and ".join(wheres))
    db.execute(sql, pk_values)
    raw = "delete from {} where {}".format(quote_identifier(table), where)
    db.execute(raw)  # want "this query was built with `str.format` before it is run"
"#,
    );
}
