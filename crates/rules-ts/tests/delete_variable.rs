mod common;

use common::example;

#[test]
fn delete_variable() {
    example(
        "delete-variable",
        r#"
let cache: Record<string, number> | undefined = {};

function f(param: number, obj: { a?: number }) {
  delete cache; // want "`delete` cannot remove the variable `cache`"
  delete param; // want "`delete` cannot remove the variable `param`"
  delete (f); // want "`delete` cannot remove the variable `f`"
  delete obj.a;
  delete cache?.["x"];
  delete undeclared;
}
"#,
    );
}
