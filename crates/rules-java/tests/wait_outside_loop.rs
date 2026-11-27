mod common;

use common::example;

#[test]
fn wait_outside_loop() {
    example(
        "wait-outside-loop",
        r#"
class Queue {
  private boolean ready;

  synchronized void await() throws InterruptedException {
    if (!ready) {
      wait(); // want "`wait()` is not in a loop"
    }
    while (!ready) {
      wait(100);
    }
  }
}
"#,
    );
}
