mod common;

use common::example;

#[test]
fn unchecked_optional_get() {
    example(
        "unchecked-optional-get",
        r#"
import java.util.Optional;

class Users {
  String name(Optional<String> found, Optional<String> other) {
    String a = found.get(); // want "`found.get()` throws when the `Optional` is empty"
    if (other.isPresent()) {
      return other.get();
    }
    return a;
  }
}
"#,
    );
}
