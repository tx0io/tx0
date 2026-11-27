mod common;

use common::example;

#[test]
fn boxed_identity() {
    example(
        "boxed-identity",
        r#"
class Counters {
  boolean same(Integer a, Integer b, Long c, int d, Boolean e, Boolean f, Object o) {
    boolean r = a == b; // want "`a == b` compares the references of two boxed numbers"
    r = a != b; // want "`a != b` compares the references"
    r = a == d;
    r = e == f;
    r = a == o;
    r = c == null;
    return r;
  }

  static boolean equal(Long x, Long y) {
    return x == y || (x != null && x.equals(y));
  }
}
"#,
    );
}
