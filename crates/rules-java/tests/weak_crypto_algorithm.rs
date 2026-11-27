mod common;

use common::example;

#[test]
fn weak_crypto_algorithm() {
    example(
        "weak-crypto-algorithm",
        r#"
import java.security.MessageDigest;
import javax.crypto.Cipher;
import javax.net.ssl.SSLContext;

class Crypto {
  void setup() throws Exception {
    MessageDigest a = MessageDigest.getInstance("MD5"); // want "`MD5` is a digest whose collisions can be computed"
    MessageDigest b = MessageDigest.getInstance("SHA-256");
    Cipher c = Cipher.getInstance("DES/CBC/PKCS5Padding"); // want "`DES/CBC/PKCS5Padding` is a cipher"
    Cipher d = Cipher.getInstance("AES"); // want "`AES` uses ECB mode"
    Cipher e = Cipher.getInstance("AES/GCM/NoPadding");
    Cipher f = Cipher.getInstance("RSA/ECB/NoPadding"); // want "is RSA without padding"
    SSLContext g = SSLContext.getInstance("TLSv1"); // want "`TLSv1` is a protocol version with known attacks"
    SSLContext h = SSLContext.getInstance("TLSv1.3");
  }
}
"#,
    );
}
