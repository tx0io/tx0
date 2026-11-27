mod common;

use common::example;

#[test]
fn duplicate_condition() {
    example(
        "duplicate-condition",
        r#"
class Dispatch {
  int route(int code, String name, java.util.Iterator<String> it) {
    if (code == 1) {
      return 1;
    } else if (code == 2) {
      return 2;
    } else if (code == 1) { // want "the condition `code == 1` repeats an earlier one"
      return 3;
    }
    if (name == null) {
      return 0;
    } else if ((name == null)) { // want "the condition `name == null` repeats an earlier one"
      return 1;
    }
    if (it.hasNext()) {
      it.next();
    } else if (it.hasNext()) {
      return 4;
    }
    if (code > 0) {
      return 5;
    }
    if (code > 0) {
      return 6;
    }
    return 7;
  }
}
"#,
    );
}
