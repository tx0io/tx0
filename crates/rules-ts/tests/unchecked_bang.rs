mod common;

use common::example;

#[test]
fn unchecked_bang() {
    example(
        "unchecked-bang",
        r#"
function first(items: string[] | undefined) {
  return items!.length; // want "this `!` asserts a value is set without checking"
}

function count(items: string[] | undefined) {
  return items?.length ?? 0;
}
"#,
    );
}
