mod common;

use common::example;

#[test]
fn predictable_secret() {
    example(
        "predictable-secret",
        r#"
import java.util.Random;
import java.util.concurrent.ThreadLocalRandom;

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

  void session() {
    long csrfToken = ThreadLocalRandom.current().nextLong(); // want "`csrfToken` gets a value that can be predicted"
    int notPresent = random.nextInt();
    double footprint = Math.random();
  }
}
"#,
    );
}
