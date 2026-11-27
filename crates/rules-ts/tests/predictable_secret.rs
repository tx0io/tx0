mod common;

use common::example;

#[test]
fn predictable_secret() {
    example(
        "predictable-secret",
        r#"
function makeToken() {
  return Math.random().toString(36).slice(2); // want "`makeToken` is made with `Math.random`"
}
const sessionId = Math.random(); // want "`sessionId` is made with `Math.random`"
const jitter = Math.random() * 100;
"#,
    );
}
