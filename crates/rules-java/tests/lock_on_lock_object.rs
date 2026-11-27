mod common;

use common::example;

#[test]
fn lock_on_lock_object() {
    example(
        "lock-on-lock-object",
        r#"
import java.util.concurrent.locks.ReentrantLock;

class Cache {
  private final ReentrantLock lock = new ReentrantLock();
  private final Object monitor = new Object();
  int size;

  void grow() {
    synchronized (lock) { // want "this takes the monitor of `lock`, not the lock it implements"
      size++;
    }
    synchronized (monitor) {
      size++;
    }
    lock.lock();
    try {
      size++;
    } finally {
      lock.unlock();
    }
  }
}
"#,
    );
}
