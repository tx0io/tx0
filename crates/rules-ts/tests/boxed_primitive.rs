mod common;

use common::example;

#[test]
fn boxed_primitive() {
    example(
        "boxed-primitive",
        r#"
function flags(raw: string) {
  const off = new Boolean(false); // want "`new Boolean` creates a wrapper object"
  const name = new String(raw); // want "`new String` creates a wrapper object"
  const count = Number(raw);
  return [off, name, count];
}
function shadowed(String: any) {
  return new String("a");
}
"#,
    );
}

mod fixes;

#[test]
fn boxed_primitive_fixes() {
    let (out, _) = fixes::fixed("boxed-primitive", "const a = new Number(x);\n");
    assert_eq!(out, "const a = Number(x);\n");
}
