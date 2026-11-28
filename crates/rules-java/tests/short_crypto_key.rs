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

#[test]
fn short_crypto_key_small_key() {
    example(
        "short-crypto-key",
        r#"
import java.security.KeyPairGenerator;
import java.security.spec.RSAKeyGenParameterSpec;
import javax.crypto.KeyGenerator;

class Keys {
  void make(KeyPairGenerator given) throws Exception {
    KeyPairGenerator rsa = KeyPairGenerator.getInstance("RSA");
    rsa.initialize(1024); // want "a 1024-bit RSA key can be broken"
    KeyPairGenerator strong = KeyPairGenerator.getInstance("RSA");
    strong.initialize(3072);
    KeyGenerator aes = KeyGenerator.getInstance("AES");
    aes.init(64); // want "a 64-bit AES key can be broken"
    given.initialize(512);
    Object spec = new RSAKeyGenParameterSpec(512, RSAKeyGenParameterSpec.F4); // want "a 512-bit RSA key"
  }
}
"#,
    );
}
