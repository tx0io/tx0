mod common;

use common::example;

#[test]
fn single_use_random() {
    example(
        "single-use-random",
        r#"
import java.util.Random;

class Picker {
  private final Random shared = new Random();

  int pick(int n) {
    int a = new Random().nextInt(n); // want "a new `Random` is created for one call of `nextInt`"
    return a + shared.nextInt(n);
  }
}
"#,
    );
}
