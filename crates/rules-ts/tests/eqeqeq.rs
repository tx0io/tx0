mod common;

use common::example;

#[test]
fn eqeqeq() {
    example(
        "eqeqeq",
        r#"
function check(value: unknown, count: number) {
  if (value == 1) { // want "use `===` instead of `==`"
    return 1;
  }
  if (typeof value != "string") { // want "use `!==` instead of `!=`"
    return 2;
  }
  if (value == null || null != value) {
    return 3;
  }
  return count === 1 || value !== undefined;
}
"#,
    );
}

mod fixes;

#[test]
fn eqeqeq_fixes() {
    use tx0_diagnostics::Applicability::{Safe, Unsafe};
    let text = "const a = typeof x == 'string';\nconst b = 1 != 2;\nconst c = x == 1;\nconst d = 'a' == 1;\n";
    let (out, applicabilities) = fixes::fixed("eqeqeq", text);
    assert_eq!(
        out,
        "const a = typeof x === 'string';\nconst b = 1 !== 2;\nconst c = x === 1;\nconst d = 'a' === 1;\n"
    );
    assert_eq!(applicabilities, [Safe, Safe, Unsafe, Unsafe]);
}

#[test]
fn eqeqeq_fixes_are_safe_only_for_literals_of_one_type() {
    use tx0_diagnostics::Applicability::{Safe, Unsafe};
    let cases = [
        ("1n == 0x2n", Safe),
        ("true != false", Safe),
        ("-1 == (2)", Safe),
        ("`a` == 'a'", Safe),
        ("`a${x}` == 'a'", Unsafe),
        ("-x == 1", Unsafe),
        ("+1 == 1", Unsafe),
        ("-(-1) == 1", Unsafe),
        ("/a/ == x", Unsafe),
        ("1n == 1", Unsafe),
    ];
    for (expr, applicability) in cases {
        let (_, applicabilities) = fixes::fixed("eqeqeq", &format!("const a = {expr};\n"));
        assert_eq!(applicabilities, [applicability], "{expr}");
    }
}
