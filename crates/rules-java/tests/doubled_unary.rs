mod common;

use common::example;

#[test]
fn doubled_unary() {
    example(
        "doubled-unary",
        r#"
class Flags {
  boolean check(boolean ready, int mask, int n) {
    boolean a = !!ready; // want "`!!ready` applies the same operator twice"
    int b = ~~mask;
    int c = - -n; // want "`- -n` applies the same operator twice"
    int d = -(-n + 1);
    return a || !ready;
  }
}
"#,
    );
}

mod fixes;

#[test]
fn doubled_unary_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  boolean f(boolean x) {\n    return !!x;\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("doubled-unary", text);
    assert_eq!(out, "class A {\n  boolean f(boolean x) {\n    return x;\n  }\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
