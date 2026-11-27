mod common;

use common::example;

#[test]
fn key_set_lookup() {
    example(
        "key-set-lookup",
        r#"
import java.util.Map;

class Totals {
  int sum(Map<String, Integer> counts) {
    int total = 0;
    for (String key : counts.keySet()) {
      total += counts.get(key); // want "each value of `counts` is looked up again by its key"
    }
    for (Map.Entry<String, Integer> e : counts.entrySet()) {
      total += e.getValue();
    }
    return total;
  }
}
"#,
    );
}
