mod common;

use common::example;

#[test]
fn explicit_any() {
    example(
        "explicit-any",
        r#"
function parse(input: any): unknown { // want "`any` switches off type checking here"
  const data = JSON.parse(input) as any; // want "`any` switches off type checking here"
  const safe: unknown = data;
  return safe;
}
"#,
    );
}
