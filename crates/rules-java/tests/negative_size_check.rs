mod common;

use common::example;

#[test]
fn negative_size_check() {
    example(
        "negative-size-check",
        r#"
import java.util.List;
import java.util.Map;

class Sizes {
  boolean f(List<String> list, Map<String, Integer> map, String s, int[] array, Custom custom) {
    if (list.size() < 0) { // want "`list.size() < 0` is always false: `list.size()` is never negative"
      return true;
    }
    if (array.length >= 0) { // want "`array.length >= 0` is always true"
      return true;
    }
    if (0 > s.length()) { // want "`0 > s.length()` is always false"
      return true;
    }
    if (0 <= map.size()) { // want "is always true"
      return true;
    }
    return list.size() <= 0 || array.length > 0 || s.length() == 0 || custom.size() < 0 || custom.length < 0;
  }

  static class Custom {
    int length = -1;

    int size() {
      return -1;
    }
  }
}
"#,
    );
}
