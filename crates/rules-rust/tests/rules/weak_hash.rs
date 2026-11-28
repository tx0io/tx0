use crate::common::example;

#[test]
fn weak_hash() {
    example(
        "weak-hash",
        r#"
fn digest(data: &[u8]) {
    let a = md5::compute(data); // want "MD5 is broken"
    let mut h = sha1::Sha1::new(); // want "SHA-1 is broken"
    let b = sha2::Sha256::new();
}
"#,
    );
}
