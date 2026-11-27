mod common;

use common::example;

#[test]
fn lock_on_get_class() {
    example(
        "lock-on-get-class",
        r#"
class Counter {
  static int total;

  void add() {
    synchronized (getClass()) { // want "`getClass()` is a different lock in each subclass"
      total++;
    }
    synchronized (this.getClass()) { // want "`getClass()` is a different lock"
      total++;
    }
    synchronized (Counter.class) {
      total++;
    }
  }
}
"#,
    );
}
