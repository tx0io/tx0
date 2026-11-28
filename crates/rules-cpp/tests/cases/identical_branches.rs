use super::common;

use common::example;

#[test]
fn identical_branches() {
    example(
        "identical-branches",
        r#"
void log_value(int v);

int choose(int c, int a, int b)
{
  if (c) // want "both branches of the `if` do the same"
    log_value(a);
  else
    log_value(a);

  if (c > 1) { // want "both branches of the `if` do the same"
    a++;
    b--;
  } else {
    a++;
    b--;
  }

  if (c)
    a = 1;
  else if (b)
    a = 1;

  if (c)
    a = 2;
  else
    a = 3;

  if (c) {
  } else {
  }

  if (c)
    log_value(a);
#ifdef DEBUG
  else
    log_value(a);
#endif

  return c ? a : a; // want "both branches of the conditional expression are `a`"
}
"#,
    );
}
