mod common;

use common::example;

#[test]
fn optional_also_undefined() {
    example(
        "optional-also-undefined",
        r#"
function draw(color?: string | undefined) { // want "`?` already allows `undefined` here"
  return color;
}
interface Options {
  size?: number | undefined; // want "`?` already allows `undefined` here"
  name?: string;
}
"#,
    );
}
