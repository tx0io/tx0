mod common;
mod fixes;

use common::example;

#[test]
fn compared_with_nan() {
    example(
        "compared-with-nan",
        r#"
class Stats {
  boolean missing(double value) {
    return value == Double.NaN; // want "this comparison with `Double.NaN` is always false"
  }

  boolean present(float value) {
    return Float.NaN != value; // want "this comparison with `Float.NaN` is always true"
  }

  boolean below(double value) {
    return value < Double.NaN; // want "this comparison with `Double.NaN` is always false"
  }

  boolean checked(double value) {
    return Double.isNaN(value) || value == 0.0;
  }

  boolean boxed(Double value) {
    return value.equals(Double.NaN);
  }

  double fallback() {
    return Double.NaN;
  }
}
"#,
    );
}

#[test]
fn compared_with_nan_fix() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  boolean f(double x, double y) {\n    return x + y != Double.NaN || x == Double.NaN;\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("compared-with-nan", text);
    assert_eq!(
        out,
        "class A {\n  boolean f(double x, double y) {\n    return !Double.isNaN(x + y) || Double.isNaN(x);\n  }\n}\n"
    );
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}

#[test]
fn format_conversion_mismatch() {
    example(
        "format-conversion-mismatch",
        r#"
import java.math.BigDecimal;
import java.util.Locale;

class Report {
  String items(String count) {
    return String.format("%d items", count); // want "`%d` takes an integer, but this argument is a `String`"
  }

  String price(int cents) {
    return String.format(Locale.ROOT, "%.2f EUR", cents); // want "`%f` takes a floating-point number, but this argument is a `int`"
  }

  void hex(double value) {
    System.out.printf("%x%n", value); // want "`%x` takes an integer, but this argument is a `double`"
  }

  String initial(String name) {
    return "%c.".formatted(name); // want "`%c` takes a character or code point, but this argument is a `String`"
  }

  String stamp(int seconds, String user) {
    return String.format("%2$s at %1$tT", seconds, user); // want "`%t` takes a date, a time or a `long` of milliseconds, but this argument is a `int`"
  }

  String letter(char c) {
    return String.format("%d", c); // want "`%d` takes an integer, but this argument is a `char`"
  }

  // Not reported: conversions that take the argument, or arguments of unknown type.
  String fine(int count, double ratio, char c, long millis, BigDecimal amount, Object any, String name) {
    return String.format("%d %.1f %c %c %tF %.2f %s %s %d", count, ratio, c, count, millis, amount, any, name, any);
  }

  String all(Object[] values) {
    return String.format("%d %d", values);
  }

  String text(int count) {
    return String.format("%s and %b", count, count);
  }
}
"#,
    );
}

#[test]
fn float_assertion_without_delta() {
    example(
        "float-assertion-without-delta",
        r#"
import static org.junit.Assert.assertEquals;

import org.junit.Assert;
import org.junit.Test;

public class RatioTest {
  @Test
  public void ratio() {
    double ratio = 0.5;
    float scale = 2f;
    int count = 3;
    Double boxed = 0.5;
    assertEquals(0.5, ratio); // want "this `assertEquals` of floating-point numbers always fails in JUnit 4"
    Assert.assertEquals("scale", 2, scale); // want "this `assertEquals` of floating-point numbers always fails in JUnit 4"
    assertEquals(0.5, ratio, 1e-9);
    assertEquals("ratio", 0.5, ratio, 1e-9);
    assertEquals(3, count);
    assertEquals(3L, (long) count);
    assertEquals((Object) boxed, boxed);
  }
}
"#,
    );
}
