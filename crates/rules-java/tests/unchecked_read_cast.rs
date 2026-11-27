mod common;

use common::example;

#[test]
fn unchecked_read_cast() {
    example(
        "unchecked-read-cast",
        r#"
import java.io.IOException;
import java.io.Reader;

class Chars {
  void copy(Reader reader, StringBuilder out) throws IOException {
    char c = (char) reader.read(); // want "`reader.read()` is cast to `char` before it is compared with -1"
    int next = reader.read();
    if (next != -1) {
      out.append((char) next);
    }
    out.append(c);
  }
}
"#,
    );
}
