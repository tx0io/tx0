mod common;

use common::example;

#[test]
fn ignored_read_count() {
    example(
        "ignored-read-count",
        r#"
import java.io.IOException;
import java.io.InputStream;

class Header {
  byte[] read(InputStream in) throws IOException {
    byte[] header = new byte[16];
    in.read(header); // want "the number of elements read into `header` is dropped"
    int n = in.read(header, 0, 4);
    in.read();
    return header;
  }
}
"#,
    );
}
