mod common;

use common::example;

#[test]
fn finalize_without_super() {
    example(
        "finalize-without-super",
        r#"
class Base {
  protected void finalize() throws Throwable {
  }
}

class Native extends Base {
  @Override
  protected void finalize() throws Throwable { // want "`finalize()` does not call `super.finalize()`"
    free();
  }

  void free() {}
}

class Careful extends Base {
  @Override
  protected void finalize() throws Throwable {
    try {
      free();
    } finally {
      super.finalize();
    }
  }

  void free() {}
}
"#,
    );
}
