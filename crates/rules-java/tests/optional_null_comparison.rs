mod common;

use common::example;

#[test]
fn optional_null_comparison() {
    example(
        "optional-null-comparison",
        r#"
import java.util.Optional;
import java.util.OptionalInt;

class Optionals {
  Optional<String> cached;

  boolean f(Optional<String> name, OptionalInt count, String plain) {
    if (name == null) { // want "`name` is an `Optional`, which should never be null"
      return false;
    }
    if (null != count) { // want "`count` is an `OptionalInt`, which should never be null"
      return true;
    }
    return cached != null || plain == null || name.isPresent(); // want "`cached` is an `Optional`"
  }
}
"#,
    );
}
