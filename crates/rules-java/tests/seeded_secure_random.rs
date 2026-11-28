mod common;

use common::example;

#[test]
fn seeded_secure_random() {
    example(
        "seeded-secure-random",
        r#"
import java.security.SecureRandom;

class Seeds {
  void make() {
    SecureRandom a = new SecureRandom("fixed".getBytes()); // want "this seed is written in the source"
    SecureRandom b = new SecureRandom();
    b.setSeed(42L); // want "this seed is written in the source"
    b.setSeed(System.nanoTime());
  }
}
"#,
    );
}

#[test]
fn seeded_secure_random_fixed_secure_seed() {
    example(
        "seeded-secure-random",
        r#"
import java.security.SecureRandom;

class Tokens {
  void make(byte[] entropy) {
    SecureRandom a = new SecureRandom("seed".getBytes()); // want "this seed is written in the source, so the values can be predicted"
    SecureRandom b = new SecureRandom();
    b.setSeed(42L); // want "this seed is written in the source"
    b.setSeed(entropy);
    SecureRandom c = new SecureRandom(entropy);
  }
}
"#,
    );
}
