mod common;

use common::example;

#[test]
fn catch_throwable() {
    example(
        "catch-throwable",
        r#"
class Jobs {
  void run(Runnable task) {
    try {
      task.run();
    } catch (Throwable t) { // want "catching `Throwable` also catches errors"
      log(t);
    }
    try {
      task.run();
    } catch (java.lang.Error e) { // want "catching `java.lang.Error`"
      log(e);
    }
    try {
      task.run();
    } catch (Throwable t) {
      cleanup();
      throw t;
    }
    try {
      task.run();
    } catch (RuntimeException e) {
      log(e);
    }
  }

  void log(Throwable t) {}

  void cleanup() {}
}
"#,
    );
}
