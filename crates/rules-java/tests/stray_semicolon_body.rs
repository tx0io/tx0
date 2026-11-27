mod common;

use common::example;

#[test]
fn stray_semicolon_body() {
    example(
        "stray-semicolon-body",
        r#"
class Loops {
  void run(boolean ready, java.util.Queue<String> queue) {
    if (ready); // want "this `;` is the whole body of the `if`"
    {
      queue.clear();
    }
    while (queue.poll() != null);
    while (ready); // want "this `;` is the whole body of the `while`"
    for (int i = 0; i < 3; i++)
      ;
  }
}
"#,
    );
}
