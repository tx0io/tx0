mod common;

use common::example;

#[test]
fn string_identity() {
    example(
        "string-identity",
        r#"
class Names {
  static final String ADMIN = "admin";

  boolean check(String name, String other, Object o) {
    boolean r = name == "admin"; // want "compares the references of two strings"
    r = name != other; // want "`name != other` compares the references"
    r = ADMIN == "admin";
    r = name == null;
    r = name == o;
    r = name.isEmpty();
    return r;
  }

  static boolean same(String a, String b) {
    return a == b || a != null && a.equals(b);
  }
}
"#,
    );
}
