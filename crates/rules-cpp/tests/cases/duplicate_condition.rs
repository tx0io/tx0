use super::common;

use common::example;

#[test]
fn duplicate_condition() {
    example(
        "duplicate-condition",
        r#"
#define READY (status & 1)

extern volatile int hw;
int poll(void);

int classify(int n, int status, const char *s)
{
  if (n == 1)
    return 1;
  else if (n == 2)
    return 2;
  else if (n == 1) // want "the condition `n == 1` repeats an earlier one of the chain"
    return 3;

  if (s[0] == 'a') {
    return 4;
  } else if (s[0] == 'b') {
    return 5;
  } else if ((s[0] == 'a')) { // want "the condition `s[0] == 'a'` repeats an earlier one"
    return 6;
  }

  if (poll())
    return 7;
  else if (poll())
    return 8;

  if (READY)
    return 9;
  else if (READY)
    return 10;

  if (hw)
    return 11;
  else if (hw)
    return 12;

  if (n++ > 3)
    return 13;
  else if (n++ > 3)
    return 14;
  return 0;
}
"#,
    );
}

#[test]
fn branches_of_conditional_directives_are_not_compared() {
    example(
        "duplicate-condition",
        r#"
int pick(int n)
{
  if (n == 1)
    return 1;
#ifdef SMALL
  else if (n == 1)
    return 2;
#endif
  else if (n == 3)
    return 3;
  else if (n == 3) // want "the condition `n == 3` repeats an earlier one"
    return 4;
  return 0;
}
"#,
    );
}
