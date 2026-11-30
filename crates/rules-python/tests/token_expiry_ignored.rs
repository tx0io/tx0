mod common;

use common::{example, example_at};

#[test]
fn token_expiry_ignored() {
    example(
        "token-expiry-ignored",
        r#"
import jwt

def read(token, key, options):
    a = jwt.decode(token, key, algorithms=["HS256"], options={"verify_exp": False})  # want "this token is accepted however long ago it expired"
    b = jwt.decode(token, key, algorithms=["HS256"], options={"verify_exp": True, "require": ["exp"]})
    c = jwt.decode(token, key, algorithms=["HS256"], options=options)
    d = jwt.decode(token, key, algorithms=["HS256"], leeway=30)
    e = other.decode(token, options={"verify_exp": False})
    return a, b, c, d, e
"#,
    );
}

#[test]
fn token_expiry_ignored_in_tests() {
    example_at(
        "token-expiry-ignored",
        "tests/test_tokens.py",
        r#"
import jwt

def test_old(token, key):
    assert jwt.decode(token, key, algorithms=["HS256"], options={"verify_exp": False})
"#,
    );
}
