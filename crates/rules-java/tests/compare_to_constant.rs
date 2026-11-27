mod common;

use common::example;

#[test]
fn compare_to_constant() {
    example(
        "compare-to-constant",
        r#"
import java.math.BigInteger;
import java.util.Comparator;

class Order {
  boolean before(String a, String b, Comparator<String> order, BigInteger x, BigInteger y) {
    boolean r = a.compareTo(b) == -1; // want "assumes `compareTo` returns exactly -1"
    r = order.compare(a, b) != 1; // want "assumes `compare` returns exactly 1"
    r = 1 == a.compareTo(b); // want "assumes `compareTo` returns exactly 1"
    r = a.compareTo(b) < 0;
    r = a.compareTo(b) == 0;
    r = x.compareTo(y) == 1;
    r = x.add(y).abs().compareTo(y) == -1;
    return r;
  }
}
"#,
    );
}
