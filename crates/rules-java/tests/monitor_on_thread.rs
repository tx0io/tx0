mod common;

use common::example;

#[test]
fn monitor_on_thread() {
    example(
        "monitor-on-thread",
        r#"
class Runner {
  void stop(Thread worker) throws InterruptedException {
    synchronized (worker) {
      worker.wait(); // want "`wait` uses the monitor of the thread `worker`"
    }
    Object lock = new Object();
    synchronized (lock) {
      lock.notifyAll();
    }
  }
}
"#,
    );
}
