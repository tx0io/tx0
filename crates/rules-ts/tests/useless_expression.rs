mod common;

use common::example;

#[test]
fn useless_expression() {
    example(
        "useless-expression",
        r#"
function check(x: number, done: boolean, ready: boolean) {
  "use strict";
  x === 1; // want "this expression has no effect"
  x + 1; // want "this expression has no effect"
  !done; // want "this expression has no effect"
  ready && start();
  void x;
  x++;
  return x;
}
function start() {}
"#,
    );
}
