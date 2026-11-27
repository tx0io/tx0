mod common;

use common::example;

#[test]
fn use_before_declaration() {
    example(
        "use-before-declaration",
        r#"
export function setup() {
  console.log(total); // want "`total` is used before its declaration runs"
  const total = 1;
  const read = () => later;
  const later = 2;
  return read() + total;
}
"#,
    );
}
