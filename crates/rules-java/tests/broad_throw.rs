mod common;

use common::example;

#[test]
fn broad_throw() {
    example(
        "broad-throw",
        r#"
class Accounts {
  void withdraw(int amount) throws Exception {
    if (amount < 0) {
      throw new IllegalArgumentException("negative");
    }
    if (amount > 100) {
      throw new RuntimeException("too much"); // want "a generic `RuntimeException` is thrown"
    }
    if (amount == 50) {
      throw new Exception("odd"); // want "a generic `Exception` is thrown"
    }
  }
}
"#,
    );
}
