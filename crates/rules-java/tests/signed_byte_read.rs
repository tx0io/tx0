mod common;

use common::example;

#[test]
fn signed_byte_read() {
    example(
        "signed-byte-read",
        r#"
import java.io.InputStream;

class BufferStream extends InputStream {
  private final byte[] buffer = new byte[8];
  private int position;

  @Override
  public int read() {
    if (position == buffer.length) {
      return -1;
    }
    return buffer[position++]; // want "this returns a signed byte"
  }
}

class GoodStream extends InputStream {
  private final byte[] buffer = new byte[8];
  private int position;

  @Override
  public int read() {
    return buffer[position++] & 0xFF;
  }
}
"#,
    );
}
