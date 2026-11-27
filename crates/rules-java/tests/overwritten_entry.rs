mod common;

use common::example;

#[test]
fn overwritten_entry() {
    example(
        "overwritten-entry",
        r#"
import java.util.Map;

class Headers {
  void fill(Map<String, String> headers, int[] values, int i) {
    headers.put("Accept", "json");
    headers.put("Accept", "xml"); // want "this replaces the value just stored at `"Accept"` in `headers`"
    headers.put("Content", headers.get("Accept"));
    values[i] = 1;
    values[i] = 2; // want "this replaces the value just stored at `i` in `values`"
    i++;
    values[i] = values[i] + 1;
  }
}
"#,
    );
}
