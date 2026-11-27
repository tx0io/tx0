mod common;

use common::example;

#[test]
fn inexact_bigdecimal_literal() {
    example(
        "inexact-bigdecimal-literal",
        r#"
import java.math.BigDecimal;
import java.math.MathContext;

class Money {
  BigDecimal[] values() {
    return new BigDecimal[] {
      new BigDecimal(0.1), // want "`0.1` is not exactly representable"
      new BigDecimal(-2.675, MathContext.DECIMAL64), // want "`2.675` is not exactly representable"
      new BigDecimal(0.1f), // want "`0.1f` is not exactly representable"
      new BigDecimal(1e-3), // want "`1e-3` is not exactly representable"
      new BigDecimal(0.5),
      new BigDecimal(1.25e2),
      new BigDecimal(100.0),
      new BigDecimal("0.1"),
      new BigDecimal(1),
      BigDecimal.valueOf(0.1),
    };
  }
}
"#,
    );
}

mod fixes;

#[test]
fn inexact_bigdecimal_literal_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  Object a = new java.math.BigDecimal(0.1);\n  Object b = new java.math.BigDecimal(-1_0.3d);\n}\n";
    let (out, applicabilities) = fixes::fixed("inexact-bigdecimal-literal", text);
    assert_eq!(
        out,
        "class A {\n  Object a = new java.math.BigDecimal(\"0.1\");\n  Object b = new java.math.BigDecimal(\"-10.3\");\n}\n"
    );
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}
