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

#[test]
fn native_deserialization_unfiltered_deserialization() {
    example(
        "native-deserialization",
        r#"
import java.beans.XMLDecoder;
import java.io.InputStream;
import java.io.ObjectInputFilter;
import java.io.ObjectInputStream;

class Loader {
  Object load(InputStream in) throws Exception {
    ObjectInputStream objects = new ObjectInputStream(in); // want "this stream recreates any object graph its input describes"
    return objects.readObject();
  }

  Object filtered(InputStream in, ObjectInputFilter filter) throws Exception {
    ObjectInputStream objects = new ObjectInputStream(in);
    objects.setObjectInputFilter(filter);
    return objects.readObject();
  }

  Object xml(InputStream in) {
    return new XMLDecoder(in).readObject(); // want "this decoder recreates any object graph"
  }
}
"#,
    );
}
