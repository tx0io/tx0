mod common;

use common::example;

#[test]
fn monitor_without_lock() {
    example(
        "monitor-without-lock",
        r#"
class Signal {
  private final Object lock = new Object();

  void fire() {
    lock.notifyAll(); // want "`notifyAll` is called without holding the monitor"
    synchronized (lock) {
      lock.notifyAll();
    }
  }

  synchronized void fireAll() {
    notifyAll();
  }

  private void helper() {
    lock.notify();
  }
}
"#,
    );
}
