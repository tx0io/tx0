mod common;

use common::example;

#[test]
fn untyped_to_array_cast() {
    example(
        "untyped-to-array-cast",
        r#"
import java.util.List;

class Names {
  String[] all(List<String> names) {
    String[] a = (String[]) names.toArray(); // want "the `Object[]` from `toArray()` cannot be cast to `String[]`"
    Object[] b = (Object[]) names.toArray();
    String[] c = names.toArray(new String[0]);
    return a;
  }
}
"#,
    );
}
