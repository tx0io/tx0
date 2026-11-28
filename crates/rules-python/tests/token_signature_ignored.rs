mod common;

use common::example;

#[test]
fn token_signature_ignored() {
    example(
        "token-signature-ignored",
        r#"
import jwt


def claims(token, key):
    a = jwt.decode(token, options={"verify_signature": False})  # want "this token is decoded without checking its signature"
    b = jwt.decode(token, key, verify=False)  # want "this token is decoded without checking"
    c = jwt.decode(token, key, algorithms=["HS256"])
    d = jwt.decode(token, key, options={"verify_exp": False})
    return a, b, c, d
"#,
    );
}
