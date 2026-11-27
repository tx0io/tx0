mod common;

use common::example;

#[test]
fn shared_unsafe_instance() {
    example(
        "shared-unsafe-instance",
        r#"
import java.text.SimpleDateFormat;
import java.time.format.DateTimeFormatter;

class Dates {
  private static final SimpleDateFormat FORMAT = new SimpleDateFormat("yyyy-MM-dd"); // want "the `SimpleDateFormat` in this `static` field is shared between threads"
  private static final DateTimeFormatter SAFE = DateTimeFormatter.ISO_DATE;
  private final SimpleDateFormat local = new SimpleDateFormat("yyyy");
  private static java.security.MessageDigest digest; // want "the `MessageDigest` in this `static` field"
}
"#,
    );
}
