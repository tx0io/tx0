mod common;

use common::example;

#[test]
fn jwt_none_algorithm() {
    example(
        "jwt-none-algorithm",
        r#"
import jwt
from jose import jwt as jose_jwt


def decode(token, key):
    a = jwt.decode(token, key, algorithms=["HS256", "none"])  # want "tokens without a signature pass this check, since `none` is accepted"
    b = jose_jwt.decode(token, key, algorithms=("None",))  # want "tokens without a signature pass this check, since `none` is accepted"
    c = jwt.decode(token, key, algorithms=["HS256"])
    d = jwt.decode(token, key, algorithms=allowed)
    return a, b, c, d


def encode(claims, key):
    jwt.encode(claims, None, algorithm="none")  # want "this token is issued without a signature, so anyone can forge one"
    return jwt.encode(claims, key, algorithm="HS256")
"#,
    );
}
