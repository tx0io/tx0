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
PROD_DB_PASSWORD: str = "pg_prod_8f7d6s5a4"  # want "`PROD_DB_PASSWORD` is given a literal value"
SMTP_PASSWORD: str = ""
settings = {"secret_key": "a8f5f167f44f4964e6c998dee827110c"}  # want "`secret_key` is given a literal value"


class Settings:
    SECRET_KEY: str = "9f8a7c6b5d4e3f2a1b0c9d8e7f6a5b4c"  # want "`SECRET_KEY` is given a literal value"
    API_KEY: str


def connect(user_password):
    conn = psycopg2.connect(host="db", password="Tr0ub4dor")  # want "`password` is given a literal value"
    conn.password = user_password
    return conn, psycopg2.connect(password="password")
"#,
    );
}
