mod common;

use common::example;

#[test]
fn lost_exception_cause() {
    example(
        "lost-exception-cause",
        r#"
import java.io.IOException;

class Loader {
  byte[] read() {
    try {
      return load();
    } catch (IOException e) {
      throw new IllegalStateException("cannot read"); // want "the caught exception `e` is not passed on as the cause"
    }
  }

  byte[] readMessage() {
    try {
      return load();
    } catch (IOException e) {
      throw new IllegalStateException(e.getMessage()); // want "the caught exception `e` is not passed on"
    }
  }

  byte[] readWrapped() {
    try {
      return load();
    } catch (IOException e) {
      throw new IllegalStateException("cannot read", e);
    }
  }

  byte[] readCause() {
    try {
      return load();
    } catch (IOException e) {
      throw new IllegalStateException(e.getCause());
    }
  }

  byte[] readInit() {
    try {
      return load();
    } catch (IOException e) {
      IllegalStateException failure = new IllegalStateException("cannot read");
      failure.initCause(e);
      throw failure;
    }
  }

  byte[] readNested() {
    try {
      return load();
    } catch (IOException e) {
      Runnable r = () -> {
        throw new IllegalStateException("later");
      };
      throw new IllegalStateException(wrap(e));
    }
  }

  static String wrap(Exception e) {
    return e.toString();
  }

  byte[] load() throws IOException {
    return new byte[0];
  }
}
"#,
    );
}
