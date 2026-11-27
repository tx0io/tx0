mod common;

use common::example;

#[test]
fn constant_iv() {
    example(
        "constant-iv",
        r#"
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.IvParameterSpec;

class Ivs {
  void make(byte[] random) {
    IvParameterSpec a = new IvParameterSpec(new byte[16]); // want "the initialization vector is an array of zeros"
    IvParameterSpec b = new IvParameterSpec("0123456789abcdef".getBytes()); // want "the initialization vector is a constant"
    IvParameterSpec c = new IvParameterSpec(random);
    GCMParameterSpec d = new GCMParameterSpec(128, new byte[] {1, 2, 3}); // want "the initialization vector is a constant"
  }
}
"#,
    );
}

#[test]
fn constant_iv_static_iv() {
    example(
        "constant-iv",
        r#"
import java.security.SecureRandom;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.IvParameterSpec;

class Vault {
  private static final byte[] IV = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16};
  private final SecureRandom random = new SecureRandom();

  void specs() {
    Object a = new IvParameterSpec(new byte[16]); // want "the initialization vector is an array of zeros"
    Object b = new IvParameterSpec(IV); // want "the initialization vector is a constant"
    Object c = new GCMParameterSpec(128, "0123456789ab".getBytes()); // want "is a constant"
    byte[] zeros = new byte[12];
    Object d = new GCMParameterSpec(128, zeros); // want "is an array of zeros"
    byte[] fresh = new byte[12];
    random.nextBytes(fresh);
    Object e = new GCMParameterSpec(128, fresh);
  }

  Object given(byte[] iv) {
    return new IvParameterSpec(iv);
  }
}
"#,
    );
}
