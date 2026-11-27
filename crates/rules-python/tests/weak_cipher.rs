mod common;

use common::example;

#[test]
fn weak_cipher() {
    example(
        "weak-cipher",
        r#"
from Crypto.Cipher import AES, DES
from cryptography.hazmat.primitives.ciphers import algorithms, modes


def encrypt(key, iv):
    a = DES.new(key, DES.MODE_CBC, iv)  # want "the cipher DES can be broken"
    b = AES.new(key, AES.MODE_ECB)  # want "ECB mode encrypts equal blocks to equal output"
    c = algorithms.ARC4(key)  # want "the cipher ARC4 can be broken"
    d = modes.ECB()  # want "ECB mode encrypts"
    e = AES.new(key, AES.MODE_GCM)
    f = algorithms.AES(key)
    return a, b, c, d, e, f
"#,
    );
}
