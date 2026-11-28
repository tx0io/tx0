use super::common;

use common::example;

#[test]
fn not_precedence() {
    example(
        "not-precedence",
        r#"
#include <stdbool.h>

int test(int a, int b, bool flag, int mask)
{
  int r = 0;
  if (!a == b) // want "`!a` is compared with `==`, not the comparison negated"
    r++;
  if (!(a & mask) != b) // want "`!(a & mask)` is compared with `!=`"
    r++;
  if (!a == !b)
    r++;
  if (!a == 0 || !a == 1)
    r++;
  if (!a == flag)
    r++;
  if (!!a == b)
    r++;
  if (!a == (b > 2))
    r++;
  if (!a == unknown)
    r++;
  if (!(a == b))
    r++;
  return r;
}
"#,
    );
}
