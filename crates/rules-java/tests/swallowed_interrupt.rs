mod common;

use common::example;

#[test]
fn swallowed_interrupt() {
    example(
        "swallowed-interrupt",
        r#"
class Waiter {
  void pause(Object lock) {
    try {
      Thread.sleep(10);
    } catch (InterruptedException e) { // want "the interrupt status is lost here"
    }
    try {
      lock.wait();
    } catch (InterruptedException e) {
      Thread.currentThread().interrupt();
    }
    try {
      Thread.sleep(10);
    } catch (java.io.UncheckedIOException | InterruptedException e) { // want "the interrupt status is lost"
      System.out.println(e);
    }
    try {
      Thread.sleep(10);
    } catch (InterruptedException e) {
      throw new IllegalStateException(e);
    }
  }
}
"#,
    );
}
