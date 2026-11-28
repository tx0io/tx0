use super::common;

use common::example;

#[test]
fn bitwise_precedence() {
    example(
        "bitwise-precedence",
        r#"
#define MASK 0x0f

int test(unsigned flags, int a, int b, int c, char *p)
{
  int r = 0;
  if (flags & MASK == 0) // want "`MASK == 0` is compared before `&` is applied"
    r++;
  if (a == b | c) // want "`a == b` is compared before `|` is applied"
    r++;
  r += flags ^ a != b; // want "`a != b` is compared before `^` is applied"
  if ((flags & MASK) == 0)
    r++;
  if (a == b & c == 1)
    r++;
  if (a < b | !c)
    r++;
  if ((unsigned long)p < (unsigned long)&r)
    r++;
  if ((long)p < (word)&r)
    r++;
  return r;
}
"#,
    );
}
