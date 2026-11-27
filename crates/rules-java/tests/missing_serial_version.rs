mod common;

use common::example;

#[test]
fn missing_serial_version() {
    example(
        "missing-serial-version",
        r#"
import java.io.Serializable;

class Order implements Serializable { // want "`Order` is serializable but declares no `serialVersionUID`"
  int id;
}

class Item implements Serializable {
  private static final long serialVersionUID = 1L;
}

class Plain {
  int id;
}
"#,
    );
}
