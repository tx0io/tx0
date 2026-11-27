mod common;

use common::example;

#[test]
fn unthrown_exception() {
    example(
        "unthrown-exception",
        r#"
import java.io.IOException;

class Checks {
  static class AppException extends RuntimeException {}

  static class NotFound extends AppException {}

  static class Plain {}

  static class IllegalStateException {}

  Object check(int n) throws IOException {
    if (n < 0) {
      new IllegalArgumentException("negative"); // want "this `IllegalArgumentException` is created but not thrown"
    }
    if (n == 0) {
      new NotFound(); // want "this `NotFound` is created but not thrown"
    }
    if (n == 1) {
      new java.lang.UnsupportedOperationException(); // want "this `java.lang.UnsupportedOperationException` is created but not thrown"
    }
    if (n == 2) {
      new IOException("io"); // want "this `IOException` is created but not thrown"
    }
    if (n == 3) {
      throw new IllegalArgumentException("thrown");
    }
    new Plain();
    new IllegalStateException();
    new RuntimeException() {
      @Override
      public String getMessage() {
        return "anonymous";
      }
    };
    try {
      new IllegalArgumentException((String) null, null);
    } catch (NullPointerException e) {
      n++;
    }
    switch (n) {
      case 4 -> new IllegalArgumentException(); // want "this `IllegalArgumentException` is created but not thrown"
      default -> n++;
    }
    return switch (n) {
      case 5 -> new IllegalArgumentException();
      default -> new RuntimeException();
    };
  }
}
"#,
    );
}
