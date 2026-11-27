mod common;

use common::example;

#[test]
fn unsafe_negation() {
    example(
        "unsafe-negation",
        r#"
function check(key: string, object: object, value: unknown) {
  if (!key in object) { // want "`!` applies to `key` only; did you mean `!(key in object)`?"
    return 1;
  }
  if (!value instanceof Error) { // want "did you mean `!(value instanceof Error)`?"
    return 2;
  }
  return !(key in object) || !(value instanceof Error);
}
"#,
    );
}
