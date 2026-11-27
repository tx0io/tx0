mod common;

use common::example;

#[test]
fn quadratic_string_building() {
    example(
        "quadratic-string-building",
        r#"
import java.util.List;

class Csv {
  String join(List<String> cells) {
    String line = "";
    for (String cell : cells) {
      line += cell; // want "`line` is copied on every pass of the loop"
      line = line + ","; // want "`line` is copied on every pass of the loop"
      String local = "";
      local += cell;
    }
    line += "\n";
    return line;
  }
}
"#,
    );
}
