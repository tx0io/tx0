mod common;

use common::example;

#[test]
fn thread_without_task() {
    example(
        "thread-without-task",
        r#"
class Idle extends Thread { // want "`Idle` extends `Thread` but gives it nothing to run"
  Idle() {
    setDaemon(true);
  }
}

class Busy extends Thread {
  @Override
  public void run() {}
}

class Wrapped extends Thread {
  Wrapped(Runnable task) {
    super(task);
  }
}
"#,
    );
}
