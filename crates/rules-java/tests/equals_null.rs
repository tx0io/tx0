mod common;

use common::example;

#[test]
fn equals_null() {
    example(
        "equals-null",
        r#"
class Checks {
  boolean missing(Object value, String name) {
    if (value.equals(null)) { // want "`equals(null)` is always false"
      return true;
    }
    assertFalse(name.equals(null));
    return value == null || name.equals("null");
  }

  static void assertFalse(boolean value) {}
}
"#,
    );
}
