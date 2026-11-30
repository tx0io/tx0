use crate::common::example;

#[test]
fn weak_key_size() {
    example(
        "weak-key-size",
        r#"
use openssl::rsa::Rsa;
use rsa::RsaPrivateKey;

fn keys(rng: &mut Rng) {
    let a = RsaPrivateKey::new(rng, 1024).unwrap(); // want "a RSA key of 1024 bits is too short"
    let b = Rsa::generate(512).unwrap(); // want "a RSA key of 512 bits"
    let c = openssl::dsa::Dsa::generate(1_024).unwrap(); // want "a DSA key of 1024 bits"
    let d = RsaPrivateKey::new(rng, 2048).unwrap();
    let e = Rsa::generate(4096).unwrap();
    let f = Rsa::generate(bits).unwrap();
}

#[cfg(test)]
mod tests {
    #[test]
    fn small_key_for_speed() {
        let key = openssl::rsa::Rsa::generate(512).unwrap();
    }
}
"#,
    );
}
