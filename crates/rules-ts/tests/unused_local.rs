mod common;

use common::example;

#[test]
fn unused_local() {
    example(
        "unused-local",
        r#"
export function total(items: number[]) {
  const sum = items.reduce((a, b) => a + b, 0); // want "`sum` is never read"
  let count = 0; // want "`count` is never read"
  count = items.length;
  const { id, ...rest } = { id: 1, name: "x" };
  const _ignored = 1;
  function helper() { // want "`helper` is never read"
    return 1;
  }
  const used = items.length;
  return [used, rest];
}
"#,
    );
}
