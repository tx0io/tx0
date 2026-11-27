mod common;

use common::example;

#[test]
fn assignment_as_condition() {
    example(
        "assignment-as-condition",
        r#"
class Flags {
  boolean done;

  void check(boolean next, java.io.BufferedReader r) throws java.io.IOException {
    if (done = next) { // want "`done = next` assigns"
      done = false;
    }
    String line;
    while ((line = r.readLine()) != null) {
      done = line.isEmpty();
    }
    boolean x = (done = true) ? next : done; // want "`done = true` assigns"
  }
}
"#,
    );
}
