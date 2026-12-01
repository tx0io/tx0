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

#[test]
fn unchecked_optional_get_after_an_assertion() {
    example(
        "unchecked-optional-get",
        r#"
import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Optional;

class OwnerTests {
  void finds(Optional<String> owner, Optional<String> pet, Optional<String> vet, Optional<String> other) {
    assertThat(owner).isPresent();
    String a = owner.get();
    assertTrue(pet.isPresent());
    String b = pet.get();
    assertThat(vet).hasValue("x");
    String c = vet.get();
    assertThat(owner).isPresent();
    String d = other.get(); // want "`other.get()` throws when the `Optional` is empty"
  }
}
"#,
    );
}

