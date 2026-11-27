mod common;

use common::example;

#[test]
fn catch_null_pointer() {
    example(
        "catch-null-pointer",
        r#"
class Names {
  int length(String name) {
    try {
      return name.length();
    } catch (NullPointerException e) { // want "a `NullPointerException` is caught"
      return 0;
    }
  }

  int size(java.util.List<String> names) {
    try {
      return names.size();
    } catch (IllegalStateException | NullPointerException e) { // want "a `NullPointerException` is caught"
      return 0;
    } catch (RuntimeException e) {
      return -1;
    }
  }
}
"#,
    );
}
