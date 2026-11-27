mod common;

use common::example;

#[test]
fn reduce_without_initial() {
    example(
        "reduce-without-initial",
        r#"
function total(values: number[]) {
  const sum = values.reduce((acc, v) => acc + v); // want "`reduce` without an initial value throws on an empty array"
  return sum + values.reduce((acc, v) => acc + v, 0);
}
"#,
    );
}
