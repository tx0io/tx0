mod common;

use common::example;

#[test]
fn native_deserialization() {
    example(
        "native-deserialization",
        r#"
import java.io.InputStream;
import java.io.ObjectInputStream;

class Loader {
  Object load(InputStream in) throws Exception {
    try (ObjectInputStream s = new ObjectInputStream(in)) { // want "this stream recreates any object graph"
      return s.readObject();
    }
  }
}
"#,
    );
}
