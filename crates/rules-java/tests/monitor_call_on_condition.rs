mod common;

use common::example;

#[test]
fn monitor_call_on_condition() {
    example(
        "monitor-call-on-condition",
        r#"
import java.util.concurrent.locks.Condition;
import java.util.concurrent.locks.ReentrantLock;

class Gate {
  private final ReentrantLock lock = new ReentrantLock();
  private final Condition open = lock.newCondition();

  void pass() throws InterruptedException {
    lock.lock();
    try {
      open.wait(); // want "`open.wait` uses the object's monitor, not the condition"
      open.await();
      open.notifyAll(); // want "`open.notifyAll` uses the object's monitor"
    } finally {
      lock.unlock();
    }
  }
}
"#,
    );
}
