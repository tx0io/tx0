mod common;

use common::example;

#[test]
fn finalize_call() {
    example(
        "finalize-call",
        r#"
class Pool {
  void drop(Resource r) throws Throwable {
    r.finalize(); // want "`finalize()` is called explicitly"
  }

  static class Resource {
    @Override
    protected void finalize() throws Throwable {
      super.finalize();
    }
  }
}
"#,
    );
}
