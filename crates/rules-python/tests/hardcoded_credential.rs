mod common;

use common::example;

#[test]
fn hardcoded_credential() {
    example(
        "hardcoded-credential",
        r#"
import psycopg2

password = "s3cr3t-Value"  # want "`password` is given a literal value"
DB_PASSWORD = ""
API_KEY = "<your key here>"
settings = {"secret_key": "a8f5f167f44f4964e6c998dee827110c"}  # want "`secret_key` is given a literal value"


def connect(user_password):
    conn = psycopg2.connect(host="db", password="Tr0ub4dor")  # want "`password` is given a literal value"
    conn.password = user_password
    return conn, psycopg2.connect(password="password")
"#,
    );
}
