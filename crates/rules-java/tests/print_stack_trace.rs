mod common;

use common::example;

#[test]
fn print_stack_trace() {
    example(
        "print-stack-trace",
        r#"
class Worker {
  void run() {
    try {
      step();
    } catch (Exception e) {
      e.printStackTrace(); // want "the exception is printed to standard error"
      e.printStackTrace(System.out);
    }
  }

  void step() throws Exception {}
}
"#,
    );
}
