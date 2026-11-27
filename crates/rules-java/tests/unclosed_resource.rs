mod common;

use common::example;

#[test]
fn unclosed_resource() {
    example(
        "unclosed-resource",
        r#"
import java.io.FileInputStream;
import java.io.FileReader;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;

class Files {
  int first(String path) throws IOException {
    FileInputStream in = new FileInputStream(path); // want "`in` is opened but never closed"
    return in.read();
  }

  String line(String path) throws IOException {
    BufferedReader reader = new BufferedReader(new FileReader(path)); // want "`reader` is opened but never closed"
    return reader.readLine();
  }

  int closed(String path) throws IOException {
    FileInputStream in = new FileInputStream(path);
    int b = in.read();
    in.close();
    return b;
  }

  InputStream handed(String path) throws IOException {
    FileInputStream in = new FileInputStream(path);
    return in;
  }

  int managed(String path) throws IOException {
    try (FileInputStream in = new FileInputStream(path)) {
      return in.read();
    }
  }
}
"#,
    );
}
