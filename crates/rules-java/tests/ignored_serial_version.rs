mod common;

use common::example;

#[test]
fn ignored_serial_version() {
    example(
        "ignored-serial-version",
        r#"
import java.io.Serializable;

class Order implements Serializable {
  private final long serialVersionUID = 1L; // want "`serialVersionUID` is not `static`, so serialization ignores it"
}

class Item implements Serializable {
  static final int serialVersionUID = 2; // want "is not of type `long`"
}

class Good implements Serializable {
  private static final long serialVersionUID = 3L;
}
"#,
    );
}
