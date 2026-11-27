mod common;

use common::example;

#[test]
fn declaration_reassign() {
    example(
        "declaration-reassign",
        r#"
function handler() {
  return 1;
}
class Cache {}
function reset() {
  handler = () => 2; // want "`handler` names a function declaration"
  Cache = class {}; // want "`Cache` names a class declaration"
  let local = handler;
  local = () => 3;
  return local;
}
"#,
    );
}
