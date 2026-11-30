mod common;

use common::example;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"
function update(value: number, items: number[], options: { size: number }) {
  value = value; // want "`value` is assigned to itself"
  let [first, second] = items;
  [first, second] = [first, items[1]]; // want "`first` is assigned to itself"
  [first, second] = [second, first];
  options.size = options.size;
  value ||= value; // want "`value` is assigned to itself"
  value += value;
  if (first > 0) {
    value = value;
  } else value = value;
  return value + first + second;
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn self_assignment_fixes() {
    let text = "export function f(x: number) {\n  x = x;\n  return x * x;\n}\n";
    let (out, applicabilities) = fixes::fixed("self-assignment", text);
    assert_eq!(applicabilities, [Applicability::Safe]);
    assert_eq!(out, "export function f(x: number) {\n  return x * x;\n}\n");

    let text = "let a = 1, b = 2;\n[a, b] = [a, b]; // done\nuse(a, b);\n";
    let (out, applicabilities) = fixes::fixed("self-assignment", text);
    assert_eq!(applicabilities, [Applicability::Safe]);
    assert_eq!(out, "let a = 1, b = 2;\n// done\nuse(a, b);\n");

    // Without the assignment, `y` is never read.
    let text = "function g() {\n  let y = 1;\n  y ||= y;\n}\n";
    let (out, applicabilities) = fixes::fixed("self-assignment", text);
    assert_eq!(applicabilities, [Applicability::Unsafe]);
    assert_eq!(out, "function g() {\n  let y = 1;\n}\n");
}

#[test]
fn self_assignment_without_fix() {
    let rule = common::rule("self-assignment");
    let pack = tx0_ts_rules::pack_with(tx0_ts::Dialect::TYPESCRIPT, Vec::new());
    // A statement that is not alone on its line, one inside a `for` header, an array
    // assignment with only some targets the same, and one between a line without a
    // semicolon and a line that would continue it.
    let text = "let x = 1, y = 2;\nx = x; y++;\nfor (x = x; x < 3; x++) {}\n[x, y] = [x, 3];\nlet z = y\nx = x;\n(x as any)()\n";
    let report = tx0_rule::testing::run(&pack, rule.as_ref(), text);
    assert_eq!(report.findings.len(), 4, "{:?}", report.findings);
    assert!(report.findings.iter().all(|f| f.fix.is_none()), "{:?}", report.findings);
}
