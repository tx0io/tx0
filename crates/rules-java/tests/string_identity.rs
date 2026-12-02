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

  boolean calls(java.util.Map<String, Object> claims, String password) {
    boolean r = claims.get("role") == "admin"; // want "compares the references of two strings"
    r = "5f4dcc3b" != hash(password); // want "compares the references of two strings"
    r = getClass().getName() == "Names"; // want "compares the references of two strings"
    r = claims.get("role") == null;
    return r;
  }

  boolean careful(java.util.Map<String, Object> claims) {
    return "admin".equals(claims.get("role"));
  }

  native String hash(String text);
}
"#,
    );
}
