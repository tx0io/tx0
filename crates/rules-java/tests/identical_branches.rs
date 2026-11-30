mod common;

use common::example;

#[test]
fn identical_branches() {
    example(
        "identical-branches",
        r#"
import java.util.List;

class Branches {
  static final boolean DEBUG = false;

  int f(boolean ok, int n, List<Integer> items, Object value) {
    if (ok) { // want "both branches of this `if` do the same"
      n = g(n);
    } else {
      n = g(n);
    }
    if (n > 1) { // want "every branch of this `if` chain does the same"
      items.add(n);
    } else if (n > 0) {
      items.add(n);
    } else {
      items.add(n);
    }
    if (ok) n++; else n++; // want "both branches"
    if (n > 1) {
      items.add(n);
    } else if (n > 0) {
      items.add(n);
    }
    if (n > 1) {
      items.add(n);
    } else if (n > 0) {
      items.add(n);
    } else {
      items.add(1);
    }
    if (ok) {
    } else {
    }
    int a = ok ? items.get(n) : items.get(n); // want "both outcomes of this conditional expression are `items.get(n)`"
    int b = ok ? n : n + 1;
    int c = ok ? 0 : 0; // want "both outcomes of this conditional expression are `0`"
    int k = null != null ? 20 : 20;
    if (value instanceof String s) {
      n = value.hashCode();
    } else {
      n = value.hashCode();
    }
    if (DEBUG) {
      n = g(n);
    } else {
      n = g(n);
    }
    switch (n) {
      case 1:
        n = g(n);
        break;
      default:
        n = g(n);
        break;
    }
    return a + b + c + n;
  }

  int g(int n) {
    return n;
  }
}
"#,
    );
}
