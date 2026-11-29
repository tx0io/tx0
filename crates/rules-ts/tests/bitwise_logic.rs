mod common;

use common::example;

#[test]
fn bitwise_logic() {
    example(
        "bitwise-logic",
        r#"
function check(a: number, b: number, flags: number) {
  if (a > 0 | b > 0) { // want "`|` on two conditions; did you mean `||`?"
    return 1;
  }
  const ok = !a & b === 1; // want "`&` on two conditions; did you mean `&&`?"
  return ok || (flags & 4) !== 0 || (a | b);
}
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn bitwise_logic_fixes() {
    let (out, applicabilities) = fixes::fixed("bitwise-logic", "const x = a > 0 | b > 0;\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const x = a > 0 || b > 0;\n");
}
