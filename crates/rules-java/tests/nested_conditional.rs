mod common;

use common::example;

#[test]
fn nested_conditional() {
    example(
        "nested-conditional",
        r#"
class Grades {
  String grade(int score) {
    String a = score > 90 ? "A" : score > 80 ? "B" : "C"; // want "this conditional expression is nested inside another one"
    String b = score > 50 ? "pass" : "fail";
    return a + b;
  }
}
"#,
    );
}
