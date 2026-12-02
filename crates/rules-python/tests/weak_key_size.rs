mod common;

use common::example;

#[test]
fn weak_key_size() {
    example(
        "weak-key-size",
        r#"
from cryptography.hazmat.primitives.asymmetric import rsa
from Crypto.PublicKey import RSA


def keys():
    a = rsa.generate_private_key(public_exponent=65537, key_size=1024)  # want "a key of 1024 bits can be broken"
    b = RSA.generate(512)  # want "a key of 512 bits"
    c = rsa.generate_private_key(public_exponent=65537, key_size=4096)
    d = RSA.generate(2048)
    return a, b, c, d
"#,
    );
}

#[test]
fn weak_key_size_paramiko() {
    example(
        "weak-key-size",
        r#"
import paramiko


def keys():
    a = paramiko.RSAKey.generate(1024)  # want "a key of 1024 bits can be broken"
    b = paramiko.RSAKey.generate(bits=4096)
    c = paramiko.DSSKey.generate(bits=1024)  # want "a key of 1024 bits"
    return a, b, c
"#,
    );
}
