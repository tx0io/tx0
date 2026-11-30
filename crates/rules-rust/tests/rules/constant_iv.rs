use crate::common::example;

#[test]
fn constant_iv() {
    example(
        "constant-iv",
        r#"
use aes_gcm::{Aes256Gcm, Nonce, aead::Aead};

fn seal(cipher: &Aes256Gcm, data: &[u8]) -> Vec<u8> {
    let nonce = Nonce::from_slice(b"unique nonce"); // want "the nonce is a constant and repeats for every message"
    cipher.encrypt(nonce, data).unwrap()
}

fn seal_zeros(cipher: &Aes256Gcm, data: &[u8]) -> Vec<u8> {
    let nonce = Nonce::from_slice(&[0u8; 12]); // want "the nonce is a constant"
    cipher.encrypt(nonce, data).unwrap()
}

fn seal_inline(cipher: &Aes256Gcm, data: &[u8]) -> Vec<u8> {
    cipher.encrypt(b"fixed nonce!".into(), data).unwrap() // want "the nonce is a constant"
}

fn cbc(key: &[u8; 16]) -> Encryptor {
    let iv = Iv::from([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]); // want "the initialization vector is a constant"
    Encryptor::new(key.into(), &iv)
}

fn fresh(cipher: &Aes256Gcm, data: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut bytes = [0u8; 12];
    rng.fill_bytes(&mut bytes);
    let nonce = Nonce::from_slice(&bytes);
    cipher.encrypt(nonce, data).unwrap()
}

fn counter(cipher: &Aes256Gcm, data: &[u8], n: u64) -> Vec<u8> {
    let nonce = Nonce::from_slice(&nonce_bytes(n));
    cipher.encrypt(nonce, data).unwrap()
}

fn unrelated(map: &Map) -> Value {
    Value::from([1, 2, 3])
}

#[test]
fn vector() {
    let nonce = Nonce::from_slice(b"unique nonce");
}
"#,
    );
}
