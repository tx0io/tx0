mod common;

use common::example;

#[test]
fn leftover_debugger() {
    example(
        "leftover-debugger",
        r#"
function load(id: string) {
  debugger; // want "remove this `debugger` statement"
  if (id === "") debugger; // want "remove this `debugger` statement"
  return id;
}
"#,
    );
}

mod fixes;

#[test]
fn leftover_debugger_fixes() {
    let (out, _) = fixes::fixed("leftover-debugger", "f();\ndebugger;\ng();\n");
    assert_eq!(out, "f();\n\ng();\n");
}
