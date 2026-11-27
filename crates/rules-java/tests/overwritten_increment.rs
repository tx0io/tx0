mod common;

use common::example;

#[test]
fn overwritten_increment() {
    example(
        "overwritten-increment",
        r#"
class Counter {
  int count;

  void tick(int n) {
    count = count++; // want "`count = count++` stores the old value back"
    n = n--; // want "`n = n--` stores the old value back"
    count = n++;
  }
}
"#,
    );
}
