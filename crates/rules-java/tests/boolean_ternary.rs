mod common;

use common::example;

#[test]
fn boolean_ternary() {
    example(
        "boolean-ternary",
        r#"
class Checks {
  boolean ready(boolean a, int n, Boolean boxed) {
    boolean x = a ? true : false; // want "this conditional is just `a`"
    boolean y = n > 3 ? false : true; // want "this conditional is just `!(n > 3)`"
    boolean z = boxed ? true : false; // want "this conditional is just `boxed`"
    return x && y && z;
  }
}
"#,
    );
}

mod fixes;

#[test]
fn boolean_ternary_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  boolean f(boolean a, int n) {\n    boolean x = a ? true : false;\n    return n > 3 ? false : true;\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("boolean-ternary", text);
    assert_eq!(
        out,
        "class A {\n  boolean f(boolean a, int n) {\n    boolean x = a;\n    return !(n > 3);\n  }\n}\n"
    );
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}
