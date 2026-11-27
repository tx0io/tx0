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

#[test]
fn weak_crypto_algorithm_weak_hash() {
    example(
        "weak-crypto-algorithm",
        r#"
import java.security.MessageDigest;
import org.apache.commons.codec.digest.DigestUtils;
import com.google.common.hash.Hashing;

class Fingerprints {
  byte[] digest(byte[] data) throws Exception {
    MessageDigest md5 = MessageDigest.getInstance("MD5"); // want "`MD5` is a digest whose collisions can be computed"
    MessageDigest sha1 = MessageDigest.getInstance("SHA-1"); // want "`SHA-1` is a digest"
    MessageDigest good = MessageDigest.getInstance("SHA-256");
    String hex = DigestUtils.md5Hex(data); // want "`md5Hex` is a digest"
    Object guava = Hashing.sha1(); // want "`sha1` is a digest"
    Object fine = Hashing.sha256();
    return good.digest(data);
  }
}
"#,
    );
}

#[test]
fn weak_crypto_algorithm_weak_cipher() {
    example(
        "weak-crypto-algorithm",
        r#"
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;

class Vault {
  void setUp() throws Exception {
    Cipher des = Cipher.getInstance("DES/CBC/PKCS5Padding"); // want "`DES/CBC/PKCS5Padding` is a cipher whose keys or output can be recovered"
    Cipher rc4 = Cipher.getInstance("RC4"); // want "`RC4` is a cipher"
    KeyGenerator keys = KeyGenerator.getInstance("DESede"); // want "`DESede` is a cipher"
    Cipher aes = Cipher.getInstance("AES/GCM/NoPadding");
  }
}
"#,
    );
}

#[test]
fn weak_crypto_algorithm_insecure_cipher_mode() {
    example(
        "weak-crypto-algorithm",
        r#"
import javax.crypto.Cipher;

class Vault {
  void setUp() throws Exception {
    Cipher a = Cipher.getInstance("AES/ECB/PKCS5Padding"); // want "`AES/ECB/PKCS5Padding` uses ECB mode"
    Cipher b = Cipher.getInstance("AES"); // want "`AES` uses ECB mode"
    Cipher c = Cipher.getInstance("RSA/ECB/NoPadding"); // want "`RSA/ECB/NoPadding` is RSA without padding"
    Cipher d = Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding");
    Cipher e = Cipher.getInstance("AES/GCM/NoPadding");
    Cipher f = Cipher.getInstance("ChaCha20-Poly1305");
  }
}
"#,
    );
}

#[test]
fn weak_crypto_algorithm_old_tls_version() {
    example(
        "weak-crypto-algorithm",
        r#"
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;

class Client {
  void connect(SSLSocket socket) throws Exception {
    SSLContext a = SSLContext.getInstance("TLSv1"); // want "`TLSv1` is a protocol version with known attacks"
    SSLContext b = SSLContext.getInstance("TLS");
    SSLContext c = SSLContext.getInstance("TLSv1.3");
    socket.setEnabledProtocols(new String[] {"TLSv1.2", "TLSv1.1"}); // want "`TLSv1.1` is a protocol version"

    socket.setEnabledProtocols(new String[] {"TLSv1.2", "TLSv1.3"});
  }
}
"#,
    );
}
