mod common;

use common::example;

#[test]
fn null_from_to_string() {
    example(
        "null-from-to-string",
        r#"
class Node implements Cloneable {
  String name;

  @Override
  public String toString() {
    if (name == null) {
      return null; // want "`toString()` returns `null`"
    }
    java.util.function.Supplier<String> s = () -> {
      return null;
    };
    return name;
  }

  @Override
  public Node clone() {
    return null; // want "`clone()` returns `null`"
  }
}
"#,
    );
}
