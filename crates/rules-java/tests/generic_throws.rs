mod common;

use common::example;

#[test]
fn generic_throws() {
    example(
        "generic-throws",
        r#"
class Service implements AutoCloseable {
  void load() throws Exception { // want "the method declares the generic `Exception`"
  }

  void save() throws java.io.IOException {
  }

  @Override
  public void close() throws Exception {
  }

  public static void main(String[] args) throws Exception {
  }
}
"#,
    );
}
