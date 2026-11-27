mod common;

use common::example;

#[test]
fn sleep_while_locked() {
    example(
        "sleep-while-locked",
        r#"
class Poller {
  private final Object lock = new Object();

  void poll() throws InterruptedException {
    synchronized (lock) {
      Thread.sleep(100); // want "the thread sleeps while it holds a monitor"
    }
    Thread.sleep(100);
  }

  synchronized void retry() throws InterruptedException {
    Thread.sleep(10); // want "the thread sleeps while it holds a monitor"
    Runnable r = () -> {
      try {
        Thread.sleep(10);
      } catch (InterruptedException e) {
        Thread.currentThread().interrupt();
      }
    };
  }
}
"#,
    );
}
