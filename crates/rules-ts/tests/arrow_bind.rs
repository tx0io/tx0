mod common;

use common::example;

#[test]
fn arrow_bind() {
    example(
        "arrow-bind",
        r#"
class View {
  name = "v";
  handlers() {
    const a = (() => this.name).bind(this); // want "binding an arrow function does not change its `this`"
    const b = ((x: number) => x + 1).bind(null, 1); // want "binding an arrow function does not change its `this`"
    const c = function (this: View) {
      return this.name;
    }.bind(this);
    return [a, b, c];
  }
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn arrow_bind_fixes() {
    let (out, applicabilities) = fixes::fixed("arrow-bind", "const f = (() => 1).bind(this);\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const f = (() => 1);\n");
}
