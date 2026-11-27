mod common;

use common::example;

#[test]
fn lock_on_value() {
    example(
        "lock-on-value",
        r#"
class Registry {
  private final String name = "registry";
  private Integer count = 0;
  private final Object lock = new Object();

  void add() {
    synchronized (name) { // want "`name` is a string, which other code may lock too"
      count++;
    }
    synchronized (count) { // want "`count` is a boxed value"
      count++;
    }
    synchronized ("global") { // want "is a string"
      count++;
    }
    synchronized (lock) {
      count++;
    }
  }
}
"#,
    );
}
