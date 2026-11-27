mod common;

use common::example;

#[test]
fn ignored_result() {
    example(
        "ignored-result",
        r#"
import java.math.BigDecimal;
import java.math.BigInteger;

class Prices {
  String normalize(String name, BigDecimal price, BigInteger count, StringBuilder out) {
    name.trim(); // want "the result of `trim` is not used"
    name.replace('a', 'b'); // want "the result of `replace` is not used"
    price.setScale(2); // want "the result of `setScale` is not used"
    count.add(BigInteger.ONE); // want "the result of `add` is not used"
    String.format("%s", name); // want "the result of `format` is not used"
    "literal".toUpperCase(); // want "the result of `toUpperCase` is not used"
    out.append(name);
    name = name.trim();
    try {
      price.divide(BigDecimal.ZERO);
    } catch (ArithmeticException expected) {
    }
    var copy = name;
    copy.strip(); // want "the result of `strip` is not used"
    return switch (name.length()) {
      case 0 -> name.trim();
      default -> name;
    };
  }

  @Test(expected = NullPointerException.class)
  void throwsOnNull(String s) {
    s.concat(null);
  }

  void throwsInLambda(String s) {
    assertThrows(NullPointerException.class, () -> {
      s.concat(null);
    });
  }

  static void assertThrows(Class<?> type, Runnable body) {}

  @interface Test {
    Class<?> expected();
  }
}
"#,
    );
}
