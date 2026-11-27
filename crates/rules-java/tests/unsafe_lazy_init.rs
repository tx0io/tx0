mod common;

use common::example;

#[test]
fn unsafe_lazy_init() {
    example(
        "unsafe-lazy-init",
        r#"
class Holder {
  private static Holder instance;
  private static volatile Holder safe;
  private Object other;

  static Holder get() {
    if (instance == null) { // want "`instance` is checked outside the lock but is not `volatile`"
      synchronized (Holder.class) {
        if (instance == null) {
          instance = new Holder();
        }
      }
    }
    return instance;
  }

  static Holder getSafe() {
    if (safe == null) {
      synchronized (Holder.class) {
        if (safe == null) {
          safe = new Holder();
        }
      }
    }
    return safe;
  }

  synchronized Object other() {
    if (other == null) {
      other = new Object();
    }
    return other;
  }
}
"#,
    );
}
