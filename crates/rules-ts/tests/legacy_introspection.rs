mod common;

use common::example;

#[test]
fn legacy_introspection() {
    example(
        "legacy-introspection",
        r#"
function walk(node: any) {
  const parent = node.__proto__; // want "`__proto__` is a pre-standard property"
  const self = arguments.callee; // want "`arguments.callee` throws in strict code"
  return [parent, self, Object.getPrototypeOf(node)];
}
function shadow(args: any) {
  const arguments2 = args;
  return arguments2.callee;
}
"#,
    );
}
