mod common;

use common::example;

#[test]
fn truncated_random() {
    example(
        "truncated-random",
        r#"
import java.util.Random;

class Dice {
  int roll(Random random) {
    int a = (int) Math.random(); // want "casting `Math.random()` to an integer always gives 0"
    int b = (int) (Math.random() * 6);
    long c = (long) random.nextDouble(); // want "casting `random.nextDouble()` to an integer always gives 0"
    double d = (double) random.nextFloat();
    return a + b;
  }
}
"#,
    );
}
