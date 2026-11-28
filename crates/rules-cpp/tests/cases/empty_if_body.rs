use super::common;

use common::example;

#[test]
fn empty_if_body() {
    example(
        "empty-if-body",
        r#"
#include <unistd.h>

int f(int x, int fd)
{
  int r = 0;
  if (x == 1); // want "the `;` after the condition is the whole body of the `if`"
  {
    r = 1;
  }
  if (x > 2)
    ;
  if (x > 3) /* nothing */;
  if (write(fd, "", 0));
  if (x > 4); else r = 2;
  while (x-- > 0);
  if (x)
    r = 3;
  return r;
}
"#,
    );
}
