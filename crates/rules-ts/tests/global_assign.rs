mod common;

use common::example;

#[test]
fn global_assign() {
    example(
        "global-assign",
        r#"
function setup(value: number) {
  undefined = value; // want "this assignment replaces the built-in global `undefined`"
  JSON = null; // want "replaces the built-in global `JSON`"
  let Map = 1;
  Map = 2;
  return Map;
}
"#,
    );
}
