mod common;

use common::example;

#[test]
fn constant_assignment_condition() {
    example(
        "constant-assignment-condition",
        r#"
int next(void);

int f(int x, int *p)
{
  int r = 0;
  if (x = 1) // want "the condition assigns `1` to `x` instead of comparing them"
    r++;
  while (*p = 0) // want "the condition assigns `0` to `*p`"
    r++;
  do {
    r++;
  } while (x = -1); // want "the condition assigns `-1` to `x`"
  for (int i = 0; i = 'a'; i++) // want "the condition assigns `'a'` to `i`"
    r++;
  if ((x = 2))
    r++;
  if (x = next())
    r++;
  if (x == 3)
    r++;
  for (x = 0; x < 3; x++)
    r++;
  return r;
}

"#,
    );
}

mod fixes;

#[test]
fn constant_assignment_condition_fix() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "int f(int x)\n{\n  if (x = 1)\n    return 1;\n  return 0;\n}\n";
    let (out, applicabilities) = fixes::fixed("constant-assignment-condition", text);
    assert_eq!(out, "int f(int x)\n{\n  if (x == 1)\n    return 1;\n  return 0;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn constant_assignment_condition_after_a_macro() {
    // A macro between `if` and `(` makes the body look like part of the condition.
    let text = "void g(int ok, char *out)\n{\n  if LIKELY (ok)\n    *out++ = '\"';\n}\n";
    let rule = tx0_c_rules::rules()
        .into_iter()
        .find(|r| r.info().id == "tx0/c:constant-assignment-condition")
        .expect("rule exists");
    let report = tx0_rule::testing::run(&tx0_c_rules::pack_with(Vec::new()), rule.as_ref(), text);
    assert!(report.findings.is_empty(), "{:?}", report.findings);
}

