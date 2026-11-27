mod common;

use common::example;

#[test]
fn self_bulk_operation() {
    example(
        "self-bulk-operation",
        r#"
import java.util.List;

class Merge {
  List<String> left;
  List<String> right;

  void run() {
    left.addAll(left); // want "`left` is passed to its own `addAll`"
    this.right.removeAll(this.right); // want "`this.right` is passed to its own `removeAll`"
    left.addAll(right);
    boolean all = left.containsAll(right);
  }
}
"#,
    );
}
