mod common;

use common::example;

#[test]
fn finally_jump() {
    example(
        "finally-jump",
        r#"
class Streams {
  int read(java.io.InputStream in) throws java.io.IOException {
    try {
      return in.read();
    } finally {
      in.close();
      if (in.available() > 0) {
        return -1; // want "`return` leaves a `finally` block"
      }
    }
  }

  void drain(java.util.List<Runnable> tasks) {
    for (Runnable task : tasks) {
      try {
        task.run();
      } finally {
        if (tasks.isEmpty()) {
          break; // want "`break` leaves a `finally` block"
        }
        for (int i = 0; i < 3; i++) {
          if (i == 1) {
            continue;
          }
          break;
        }
        Runnable r = () -> {
          return;
        };
      }
    }
  }
}
"#,
    );
}
