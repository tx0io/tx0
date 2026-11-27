mod common;

use common::example;

#[test]
fn short_crypto_key() {
    example(
        "short-crypto-key",
        r#"
import java.security.KeyPairGenerator;
import javax.crypto.KeyGenerator;

class Keys {
  void make() throws Exception {
    KeyPairGenerator rsa = KeyPairGenerator.getInstance("RSA");
    rsa.initialize(1024); // want "a 1024-bit RSA key can be broken"
    KeyPairGenerator strong = KeyPairGenerator.getInstance("RSA");
    strong.initialize(3072);
    KeyGenerator aes = KeyGenerator.getInstance("AES");
    aes.init(64); // want "a 64-bit AES key can be broken"
  }
}
"#,
    );
}
