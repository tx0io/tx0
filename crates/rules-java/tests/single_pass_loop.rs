mod common;

use common::example;

#[test]
fn single_pass_loop() {
    example(
        "single-pass-loop",
        r#"
import java.util.List;

class Finder {
  String first(List<String> names) {
    for (String name : names) {
      return name; // want "this loop runs at most once"
    }
    while (names.isEmpty()) {
      names.add("x");
      break; // want "this loop runs at most once"
    }
    for (String name : names) {
      if (name.isEmpty()) {
        continue;
      }
      return name;
    }
    for (String name : names) {
      if (name.isEmpty()) {
        return name;
      }
    }
    return null;
  }
}
"#,
    );
}
