mod common;

use common::example;

#[test]
fn thread_run() {
    example(
        "thread-run",
        r#"
class Workers {
  void launch(Runnable task) {
    Thread worker = new Thread(task);
    worker.run(); // want "`worker.run()` runs the task in the current thread"
    new Thread(task).run(); // want "`new Thread(task).run()` runs the task"
    worker.start();
    task.run();
  }
}
"#,
    );
}
