use super::common;

use common::example;

#[test]
fn fallthrough() {
    example(
        "fallthrough",
        r#"
#include <stdlib.h>

void fatal(const char *message);

int classify(int c, int *count)
{
  int r = 0;
  switch (c) {
  case 1:
    r = 1;
  case 2: // want "the case before falls through into this one"
    r += 2;
    break;
  case 3:
    r = 3;
    /* fall through */
  case 4:
    r += 4;
    // FALLTHRU
  case 5:
    if (r)
      return r;
  case 6: // want "the case before falls through into this one"
    r = 6;
    fallthrough;
  case 7:
    fatal("seven");
  case 8:
    exit(1);
  case 9:
  case 10:
    r = 10;
    return r;
  case 11:
    {
      r = 11;
    }
  case 12: // want "the case before falls through into this one"
    r++;
  default:
    break;
  }
  switch (c) {
    int unused;
  case 1:
    r = 1;
#ifdef TWO
    break;
#endif
  case 2:
    if (r)
      break;
    else
      return 0;
  case 3:
    count[0]++;
  }
  return r;
}
"#,
    );
}
