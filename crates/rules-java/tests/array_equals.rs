mod common;

use common::example;

#[test]
fn array_equals() {
    example(
        "array-equals",
        r#"
import java.util.Arrays;
import java.util.List;
import java.util.Objects;

class Keys {
  private final byte[] digest;

  Keys(byte[] digest) {
    this.digest = digest;
  }

  boolean same(byte[] other, int[] a, int b[], List<Integer> list, Object o) {
    boolean r = digest.equals(other); // want "`digest` is an array"
    r = this.digest.equals(other); // want "`this.digest` is an array"
    r = b.equals(a); // want "`b` is an array"
    r = Objects.equals(a, b); // want "`a` is an array"
    r = Objects.equals(a, o);
    r = Arrays.equals(digest, other);
    r = list.equals(o);
    return r;
  }
}
"#,
    );
}
