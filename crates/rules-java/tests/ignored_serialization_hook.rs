mod common;

use common::example;

#[test]
fn ignored_serialization_hook() {
    example(
        "ignored-serialization-hook",
        r#"
import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;

class Session implements Serializable {
  public void writeObject(ObjectOutputStream out) throws IOException { // want "serialization never calls this `writeObject`: it is not `private`"
    out.defaultWriteObject();
  }

  private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
    in.defaultReadObject();
  }

  private static void readObjectNoData() {} // want "it is `static`"

  public void writeObject(String other) {}
}
"#,
    );
}
