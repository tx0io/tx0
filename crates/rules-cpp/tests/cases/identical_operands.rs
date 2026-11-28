use super::common;

use common::example;

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"
#include <stddef.h>

enum reg { REG_BASE = 4, REG_CTRL = 4 };

struct point {
  int x;
  double weight;
  volatile unsigned status;
};

int compare(struct point *a, struct point *b, int n, unsigned u, size_t len, char *s, double d)
{
  int r = 0;
  if (a->x == a->x) // want "both operands of `==` are `a->x`"
    r++;
  r += n - n; // want "both operands of `-` are `n`"
  r += (u & u); // want "both operands of `&` are `u`"
  if (len != len) // want "both operands of `!=` are `len`"
    r++;
  if (s < s) // want "both operands of `<` are `s`"
    r++;
  if (n > 0 && n > 0) // want "both operands of `&&` are `n > 0`"
    r++;
  if (a->x == b->x)
    r++;
  if (d != d)
    r++;
  if (a->weight == a->weight)
    r++;
  if (a->status == a->status)
    r++;
  r += REG_CTRL - REG_BASE;
  r += REG_BASE - REG_BASE;
  r += n + n;
  r += n * n;
  return r + (int)sizeof(n == n);
}
"#,
    );
}

#[test]
fn macros_and_unknown_names_are_left_alone() {
    example(
        "identical-operands",
        r#"
#define VALUE (counter)
#define SAME(a, b) ((a) == (b))

extern int counter;
int next(void);

int check(int n, mytype m)
{
  int r = 0;
  if (VALUE == VALUE)
    r++;
  if (SAME(n == n, 1))
    r++;
  if (next() == next())
    r++;
  if (m == m)
    r++;
  if (other == other)
    r++;
  if (n == n) // want "both operands of `==` are `n`"
    r++;
  return r;
}
"#,
    );
}
