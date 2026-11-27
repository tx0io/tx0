mod common;

use common::example;

#[test]
fn abs_of_hash() {
    example(
        "abs-of-hash",
        r#"
import java.util.Objects;
import java.util.Random;

class Buckets {
  int index(Object key, Random random, int size) {
    int a = Math.abs(key.hashCode()) % size; // want "`Math.abs(key.hashCode())` is negative"
    int b = Math.abs(random.nextInt()) % size; // want "is negative when a random number"
    long c = Math.abs(random.nextLong()); // want "is negative when a random number"
    int d = Math.abs(Objects.hash(key, size)); // want "is negative when a hash code"
    int e = Math.abs(System.identityHashCode(key)); // want "is negative when a hash code"
    int f = Math.abs(key.hashCode() % size);
    int g = Math.abs(random.nextInt(size));
    int h = Math.floorMod(key.hashCode(), size);
    return a + b + (int) c + d + e + f + g + h;
  }
}
"#,
    );
}
