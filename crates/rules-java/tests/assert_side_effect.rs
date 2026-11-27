mod common;

use common::example;

#[test]
fn assert_side_effect() {
    example(
        "assert-side-effect",
        r#"
import java.util.List;

class Jobs {
  int seen;

  void take(List<String> queue, String item) {
    assert queue.remove(item); // want "this runs only when assertions are enabled"
    assert seen++ < 10; // want "this runs only when assertions are enabled"
    assert queue.contains(item);
    boolean enabled = false;
    assert enabled = true;
    assert queue.stream().noneMatch(s -> s.isEmpty());
  }
}
"#,
    );
}
