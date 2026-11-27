mod common;

use common::example;

#[test]
fn sizeof_array_parameter() {
    example(
        "sizeof-array-parameter",
        r#"
#include <string.h>

typedef int row_t[8];

void clear(int a[10], char name[], char *p, row_t row, int n)
{
  int local[4];
  memset(a, 0, sizeof a); // want "`sizeof` gives the size of a pointer here, since the parameter `a` is one"
  memset(name, 0, sizeof(name)); // want "since the parameter `name` is one"
  memset(p, 0, sizeof(p));
  memset(row, 0, sizeof(row));
  memset(local, 0, sizeof(local));
  memset(a, 0, sizeof(a[0]) * n);
  {
    int a[3];
    memset(a, 0, sizeof(a));
  }
}

void old(buf)
  char buf[16];
{
  (void)sizeof(buf); // want "since the parameter `buf` is one"
}
"#,
    );
}
