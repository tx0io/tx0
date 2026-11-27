mod common;

use common::example;

#[test]
fn throw_in_finally() {
    example(
        "throw-in-finally",
        r#"
class Files {
  void copy(java.io.Closeable c) throws java.io.IOException {
    try {
      work();
    } finally {
      if (c == null) {
        throw new IllegalStateException("no stream"); // want "replaces any exception the `try` block threw"
      }
      try {
        c.close();
      } catch (java.io.IOException e) {
        throw new IllegalStateException(e); // want "replaces any exception"
      }
      try {
        c.close();
      } catch (RuntimeException e) {
        log(e);
      }
      Runnable r = () -> {
        throw new IllegalStateException();
      };
    }
  }

  void work() {}

  void log(Exception e) {}
}
"#,
    );
}
