use super::common;

use common::example;

#[test]
fn assignment_in_condition() {
    example(
        "assignment-in-condition",
        r#"
int next(void);

int f(int x, int y, int *p)
{
  int r = 0;
  if (x = y) // want "the condition assigns `y` to `x`"
    r++;
  while (x = next()) // want "the condition assigns `next()` to `x`"
    r++;
  if ((x = y))
    r++;
  while ((x = next()) != 0)
    r++;
  if (x = 1)
    r++;
  if (x == y)
    r++;
  return r + *p;
}
"#,
    );
}
