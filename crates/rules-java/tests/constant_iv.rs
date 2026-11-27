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
    IvParameterSpec a = new IvParameterSpec(new byte[16]); // want "the initialization vector is the same for every message"
    IvParameterSpec b = new IvParameterSpec("0123456789abcdef".getBytes()); // want "the initialization vector is the same"
    IvParameterSpec c = new IvParameterSpec(random);
    GCMParameterSpec d = new GCMParameterSpec(128, new byte[] {1, 2, 3}); // want "the initialization vector is the same"
  }
}
"#,
    );
}
