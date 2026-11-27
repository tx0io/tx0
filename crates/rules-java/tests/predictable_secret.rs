mod common;

use common::example;

#[test]
fn predictable_secret() {
    example(
        "predictable-secret",
        r#"
import java.util.Random;

class Tokens {
  private final Random random = new Random();

  String resetToken() {
    long token = random.nextLong(); // want "`token` gets a value that can be predicted"
    return Long.toHexString(token);
  }

  long newSalt() {
    return random.nextLong(); // want "`newSalt` gets a value that can be predicted"
  }

  int dice() {
    return random.nextInt(6);
  }
}
"#,
    );
}
