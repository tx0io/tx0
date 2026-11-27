mod common;

use common::example;

#[test]
fn early_thread_start() {
    example(
        "early-thread-start",
        r#"
class Server {
  private final Thread worker = new Thread(() -> {});

  Server() {
    worker.start(); // want "a thread is started before the constructor has finished"
  }

  void begin() {
    worker.start();
  }
}
"#,
    );
}
