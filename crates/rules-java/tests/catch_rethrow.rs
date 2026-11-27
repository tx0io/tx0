mod common;

use common::example;

#[test]
fn catch_rethrow() {
    example(
        "catch-rethrow",
        r#"
import java.io.IOException;

class Store {
  void save() throws IOException {
    try {
      write();
    } catch (IOException e) { throw e; } // want "only rethrows the exception"
    try {
      write();
    } catch (java.io.FileNotFoundException e) { throw e; } catch (IOException e) {
      log(e);
    }
    try {
      write();
    } catch (IOException e) {
      log(e);
      throw e;
    }
  }

  void write() throws IOException {}

  void log(Exception e) {}
}
"#,
    );
}
