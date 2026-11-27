mod common;

use common::example;

#[test]
fn atomic_equals() {
    example(
        "atomic-equals",
        r#"
import java.util.concurrent.atomic.AtomicInteger;

class Counters {
  private final AtomicInteger a = new AtomicInteger();
  private final AtomicInteger b = new AtomicInteger();

  boolean same() {
    boolean r = a.equals(b); // want "`a.equals(...)` compares the identity of an atomic value"
    return r || a.get() == b.get();
  }
}
"#,
    );
}
