mod common;

use common::example;

#[test]
fn digest_compared_with_equals() {
    example(
        "digest-compared-with-equals",
        r#"
import hashlib
import hmac

def valid(secret, body, signature):
    expected = hmac.new(secret, body, hashlib.sha256).hexdigest()
    if expected == signature:  # want "this compares an HMAC signature with `==`"
        return True
    mac = hmac.new(secret, body, "sha256")
    if signature != mac.digest():  # want "this compares an HMAC signature with `==`"
        return False
    if hmac.digest(secret, body, "sha256") == signature:  # want "this compares an HMAC signature with `==`"
        return True
    return hmac.compare_digest(expected, signature)

def unrelated(data, checksum):
    return hashlib.sha256(data).hexdigest() == checksum
"#,
    );
}
