mod common;

use common::example;

#[test]
fn token_without_expiry() {
    example(
        "token-without-expiry",
        r#"
from datetime import datetime, timedelta, timezone

import jwt

def issue(user, key, claims):
    a = jwt.encode({"sub": user.id, "role": user.role}, key, algorithm="HS256")  # want "this token has no expiry"
    b = jwt.encode({"sub": user.id, "exp": datetime.now(timezone.utc) + timedelta(hours=1)}, key, algorithm="HS256")
    c = jwt.encode(claims, key, algorithm="HS256")
    d = jwt.encode({**claims, "sub": user.id}, key, algorithm="HS256")
    e = jwt.encode(payload={"sub": user.id}, key=key)  # want "this token has no expiry"
    return a, b, c, d, e
"#,
    );
}
