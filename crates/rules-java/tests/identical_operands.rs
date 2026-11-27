mod common;

use common::example;

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"
import java.util.Objects;

class Ranges {
  int lower;
  volatile int state;

  boolean check(int a, long b, double d, Float f, String s, Object o, boolean flag) {
    boolean r = a < a; // want "both operands of `<` are `a`"
    r = flag && flag; // want "both operands of `&&` are `flag`"
    r = a == a; // want "both operands of `==` are `a`"
    r = s != s; // want "both operands of `!=` are `s`"
    long zero = b - b; // want "both operands of `-` are `b`"
    r = this.lower >= this.lower; // want "both operands of `>=` are `this.lower`"
    r = d != d;
    r = f == f;
    double nan = d - d;
    r = d < d; // want "both operands of `<` are `d`"
    r = state == state;
    r = next() == next();
    r = a + a > 0 || a * a > 0;
    r = 1 == 1;
    r = o.equals(o); // want "`o` is compared with itself"
    r = Objects.equals(s, s); // want "`s` is compared with itself"
    r = o.equals(s);
    assertTrue(o.equals(o));
    return r;
  }

  int next() {
    return lower++;
  }

  static void assertTrue(boolean value) {}
}
"#,
    );
}

#[test]
fn identical_operands_with_effects() {
    example(
        "identical-operands",
        r#"
class Counters {
  boolean check(int a, boolean flag) {
    boolean r = a++ == a++;
    r = --a < --a;
    r = -a < -a; // want "both operands of `<` are `-a`"
    r = !flag || !flag; // want "both operands of `||` are `!flag`"
    return r;
  }
}
"#,
    );
}
