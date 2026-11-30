mod common;

use common::example;

#[test]
fn typeof_comparison() {
    example(
        "typeof-comparison",
        r#"
function check(value: unknown) {
  if (typeof value === "strnig") { // want "`typeof` never gives "strnig"; did you mean "string"?"
    return 1;
  }
  if (typeof value == "undefined" || typeof value === "bigint" || typeof value !== "unknown") {
    return 2;
  }
  if ("nmber" !== typeof value) { // want "did you mean "number"?"
    return 3;
  }
  if (typeof value === undefined) { // want "never `undefined`"
    return 4;
  }
  if (typeof value === "array") { // want "`typeof` never gives "array""
    return 5;
  }
  return typeof value === typeof check;
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn typeof_comparison_fixes() {
    let text = "export function f(s: unknown, t: unknown, u: unknown) {\n  if (typeof s === 'strng') return 1;\n  if (\"Nubmer\" !== typeof t) return 2;\n  if (typeof u === \"array\") return 3;\n  return typeof u == undefined;\n}\n";
    let (out, applicabilities) = fixes::fixed("typeof-comparison", text);
    assert_eq!(applicabilities, [Applicability::Unsafe; 3]);
    assert_eq!(
        out,
        "export function f(s: unknown, t: unknown, u: unknown) {\n  if (typeof s === 'string') return 1;\n  if (\"number\" !== typeof t) return 2;\n  if (typeof u === \"array\") return 3;\n  return typeof u == \"undefined\";\n}\n"
    );
}
