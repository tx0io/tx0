mod common;

use common::example;

#[test]
fn null_from_compute() {
    example(
        "null-from-compute",
        r#"
import java.util.Map;

class Cache {
  void fill(Map<String, String> cache) {
    cache.computeIfAbsent("k", k -> null); // want "returning `null` from the function of `computeIfAbsent` stores nothing"
    cache.computeIfPresent("k", (k, v) -> {
      if (v.isEmpty()) {
        return null; // want "returning `null` from the function of `computeIfPresent` removes the entry"
      }
      return v;
    });
    cache.computeIfAbsent("j", k -> "value");
  }
}
"#,
    );
}
