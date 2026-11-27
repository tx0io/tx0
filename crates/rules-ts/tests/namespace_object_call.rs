mod common;

use common::example;

#[test]
fn namespace_object_call() {
    example(
        "namespace-object-call",
        r#"
function compute(values: number[]) {
  const top = Math(values); // want "`Math` is an object of functions and cannot be called"
  const data = new JSON(); // want "`JSON` is an object of functions and cannot be used with `new`"
  return [top, data, Math.max(...values)];
}
"#,
    );
}
