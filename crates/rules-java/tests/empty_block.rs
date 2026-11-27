mod common;

use common::example;

#[test]
fn empty_block() {
    example(
        "empty-block",
        r#"
class Blocks {
  static {} // want "the `initializer` block is empty"

  void run(boolean a) {
    if (a) {} // want "the `if` block is empty"
    else {
      stop();
    }
    synchronized (this) {} // want "the `synchronized` block is empty"
    if (a) {
      // nothing to do yet
    }
    while (a) {}
  }

  void stop() {}
}
"#,
    );
}
