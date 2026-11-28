use crate::common::example;

#[test]
fn weak_cipher() {
    example(
        "weak-cipher",
        r#"
fn encrypt(key: &[u8]) {
    let a = des::Des::new_from_slice(key); // want "`Des` is a broken cipher"
    let b = Cipher::aes_128_ecb(); // want "`aes_128_ecb`"
    let c = ecb::Encryptor::new(key); // want "ECB mode"
    let d = Cipher::aes_256_gcm();
}
"#,
    );
}
