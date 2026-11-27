mod common;

use common::example;

#[test]
fn null_where_empty_expected() {
    example(
        "null-where-empty-expected",
        r#"
import java.util.Optional;

class Lookup {
  Optional<String> find(String key) {
    if (key == null) {
      return null; // want "this method returns `null` although it declares an `Optional`"
    }
    java.util.function.Supplier<String> s = () -> {
      return null;
    };
    return Optional.of(null); // want "`Optional.of(null)` throws"
  }

  String plain() {
    return null;
  }
}
"#,
    );
}
