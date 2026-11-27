mod common;

use common::example;

#[test]
fn empty_catch() {
    example(
        "empty-catch",
        r#"
class Config {
  int port(String text) {
    try {
      return Integer.parseInt(text);
    } catch (NumberFormatException e) {} // want "the exception is caught and ignored"
    try {
      return Integer.parseInt(text.trim());
    } catch (NumberFormatException e) {
      // falls back to the default below
    }
    try {
      return Integer.parseInt(text.strip());
    } catch (NumberFormatException ignored) {}
    try {
      Thread.sleep(10);
    } catch (InterruptedException e) {}
    return 80;
  }
}
"#,
    );
}
