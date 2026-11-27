mod common;

use common::example;

#[test]
fn bool_literal_comparison() {
    example(
        "bool-literal-comparison",
        r#"
class Flags {
  boolean check(boolean done, Boolean boxed, java.util.List<String> list) {
    boolean r = done == true; // want "`done == true` can be written `done`"
    r = done != true; // want "`done != true` can be written `!done`"
    r = false == list.isEmpty(); // want "`false == list.isEmpty()` can be written `!list.isEmpty()`"
    r = (done && r) == false; // want "can be written `!(done && r)`"
    r = boxed == Boolean.TRUE;
    r = true == false;
    return r;
  }
}
"#,
    );
}

mod fixes;

#[test]
fn bool_literal_comparison_fixes() {
    use tx0_diagnostics::Applicability::{Safe, Unsafe};
    let text =
        "class A {\n  boolean f(boolean a, Boolean b) {\n    return a == false || b == true;\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("bool-literal-comparison", text);
    assert_eq!(out, "class A {\n  boolean f(boolean a, Boolean b) {\n    return !a || b;\n  }\n}\n");
    assert_eq!(applicabilities, [Safe, Unsafe]);
}
