mod common;

use common::example;

#[test]
fn equals_unrelated_type() {
    example(
        "equals-unrelated-type",
        r#"
class Checks {
  boolean f(String name, Integer count, Long total, Object any, int n, Character c) {
    if (name.equals(5)) { // want "`name.equals` is always false here: `String` and `Integer` objects are never equal"
      return true;
    }
    if (count.equals(0L)) { // want "`Integer` and `Long` objects"
      return true;
    }
    if (total.equals(n)) { // want "`Long` and `Integer` objects"
      return true;
    }
    if (c.equals("c")) { // want "`Character` and `String` objects"
      return true;
    }
    assertFalse(name.equals(1));
    return name.equals("5") || count.equals(0) || total.equals(0L) || any.equals(5) || name.equals(any)
        || c.equals('c');
  }

  static void assertFalse(boolean value) {}
}
"#,
    );
}
