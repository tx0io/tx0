mod common;

use common::example;

#[test]
fn weak_hash() {
    example(
        "weak-hash",
        r#"
import hashlib
from hashlib import md5


def digest(data):
    a = hashlib.md5(data)  # want "MD5 is not safe against collisions made on purpose"
    b = hashlib.sha1(data).hexdigest()  # want "SHA-1 is not safe"
    c = md5(data)  # want "MD5 is not safe"
    d = hashlib.new("sha1", data)  # want "SHA1 is not safe"
    e = hashlib.md5(data, usedforsecurity=False)
    f = hashlib.sha256(data)
    g = hashlib.new("sha256")
    return a, b, c, d, e, f, g
"#,
    );
}
