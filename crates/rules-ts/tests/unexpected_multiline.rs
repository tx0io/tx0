mod common;

use common::example;

#[test]
fn unexpected_multiline() {
    example(
        "unexpected-multiline",
        r#"
function total(items: number[] | undefined, base: any) {
  const sum = base
  (items || []).forEach(add) // want "the expression on the line above is called by this line"
  const first = base
  [0] // want "the expression on the line above is indexed by this line"
  const ok = base;
  (items || []).forEach(add);
  return [sum, first, ok];
}
function add(n: number) {
  return n;
}
"#,
    );
}
