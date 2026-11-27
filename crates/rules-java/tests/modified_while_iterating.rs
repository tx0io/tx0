mod common;

use common::example;

#[test]
fn modified_while_iterating() {
    example(
        "modified-while-iterating",
        r#"
import java.util.List;
import java.util.Map;
import java.util.concurrent.CopyOnWriteArrayList;

class Cleanup {
  void prune(List<String> names, Map<String, Integer> sizes) {
    for (String name : names) {
      if (name.isEmpty()) {
        names.remove(name); // want "`remove` changes `names` while the loop iterates over it"
      }
    }
    for (String name : names) {
      if (name.isBlank()) {
        names.remove(name);
        break;
      }
    }
    for (String name : names) {
      sizes.put(name, name.length());
    }
    CopyOnWriteArrayList<String> safe = new CopyOnWriteArrayList<>();
    for (String name : safe) {
      safe.add(name);
    }
  }
}
"#,
    );
}
