mod common;

use common::example;

#[test]
fn empty_catch() {
    example(
        "empty-catch",
        r#"
function parse(text: string) {
  try {
    return JSON.parse(text);
  } catch (e) {} // want "this `catch` block ignores the error"
  try {
    return JSON.parse(text);
  } catch { /* invalid input is fine here */ }
  try {
    return JSON.parse(text);
  } catch (e) {
    return null;
  }
}
"#,
    );
}
