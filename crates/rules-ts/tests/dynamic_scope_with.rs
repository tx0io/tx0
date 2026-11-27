mod common;

use common::example;

#[test]
fn dynamic_scope_with() {
    example(
        "dynamic-scope-with",
        r#"
function area(shape: any) {
  with (shape) { // want "`with` hides what the names inside refer to"
    return width * height;
  }
}
"#,
    );
}
