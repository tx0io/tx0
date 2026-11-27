mod common;

use common::example;

#[test]
fn finalize_override() {
    example(
        "finalize-override",
        r#"
class Handle {
  @Override
  protected void finalize() throws Throwable { // want "`finalize()` is overridden"
    release();
  }

  void finalize(int code) {}

  void release() {}
}
"#,
    );
}
