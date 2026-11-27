mod common;

use common::example;

#[test]
fn boxing_constructor() {
    example(
        "boxing-constructor",
        r#"
class Boxes {
  Object[] make(int i, String s) {
    return new Object[] {
      new Integer(i), // want "`new Integer` is deprecated for removal"
      new Long(5L), // want "`new Long` is deprecated for removal"
      new java.lang.Double(s), // want "`new Double` is deprecated for removal"
      Integer.valueOf(i),
      new StringBuilder(s),
    };
  }
}
"#,
    );
}

mod fixes;

#[test]
fn boxing_constructor_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  Object a = new Integer(1);\n  Object b = new java.lang.Long(2L);\n}\n";
    let (out, applicabilities) = fixes::fixed("boxing-constructor", text);
    assert_eq!(
        out,
        "class A {\n  Object a = Integer.valueOf(1);\n  Object b = java.lang.Long.valueOf(2L);\n}\n"
    );
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}
