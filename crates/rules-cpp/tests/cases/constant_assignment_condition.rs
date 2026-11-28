use super::common;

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

use super::fixes;

#[test]
fn constant_assignment_condition_fix() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "int f(int x)\n{\n  if (x = 1)\n    return 1;\n  return 0;\n}\n";
    let (out, applicabilities) = fixes::fixed("constant-assignment-condition", text);
    assert_eq!(out, "int f(int x)\n{\n  if (x == 1)\n    return 1;\n  return 0;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
