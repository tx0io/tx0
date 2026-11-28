mod common;

use common::project_example;

#[test]
fn override_without_supermethod() {
    project_example(
        "override-without-supermethod",
        &[
            (
                "src/a/Handler.java",
                r"
package a;

public interface Handler {
  void handle(String event);
}
",
            ),
            (
                "src/a/Impl.java",
                r#"
package a;

class Impl implements Handler {
  @Override
  public void handle(String event) {}

  @Override
  public void handleAll(String event) {} // want "`handleAll` in `Impl` is marked `@Override`, but no supertype declares it"

  @Override
  public void handle(String event, int times) {} // want "`handle` in `Impl` is marked `@Override`, but no supertype declares it"

  @Override
  public String toString() {
    return "impl";
  }
}

record Point(int x, int y) {
  @Override
  public int x() {
    return x;
  }
}

enum Mode {
  ON;

  @Override
  public String toString() {
    return name();
  }
}

class External extends java.util.ArrayList<String> {
  @Override
  public boolean add(String s) {
    return true;
  }
}
"#,
            ),
        ],
    );
}
