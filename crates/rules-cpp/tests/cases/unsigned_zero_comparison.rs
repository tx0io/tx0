use super::common;

use common::example;

#[test]
fn unsigned_zero_comparison() {
    example(
        "unsigned-zero-comparison",
        r#"
#include <stddef.h>
#include <stdbool.h>

typedef unsigned int count_t;

struct dev {
  unsigned int irq;
  int fd;
};

int check(struct dev *d, size_t n, unsigned u, count_t c, bool b, int i, ssize_t s, u32 k)
{
  int bad = 0;
  if (d->irq < 0) // want "`d->irq` is unsigned, so this comparison is always false"
    bad++;
  if (n >= 0) // want "`n` is unsigned, so this comparison is always true"
    bad++;
  if (0 > u) // want "`u` is unsigned, so this comparison is always false"
    bad++;
  if (0 <= c) // want "`c` is unsigned, so this comparison is always true"
    bad++;
  if (b < 0) // want "`b` is unsigned, so this comparison is always false"
    bad++;
  for (unsigned j = n; j >= 0; j--) // want "`j` is unsigned, so this comparison is always true"
    bad++;
  if (d->fd < 0)
    bad++;
  if (i < 0 || s < 0 || k < 0)
    bad++;
  if (u > 0 || u <= 0 || 0U < 1)
    bad++;
  if ((int)u < 0)
    bad++;
  return bad;
}
"#,
    );
}

#[test]
fn declarations_that_differ_between_branches_are_left_alone() {
    example(
        "unsigned-zero-comparison",
        r#"
#ifdef WIDE
typedef long index_t;
#else
typedef unsigned index_t;
#endif

int f(index_t i)
{
#ifdef SIGNED
  int n = 0;
#else
  unsigned n = 0;
#endif
  unsigned m = 0;
  return i < 0 || n < 0 || m < 0; // want "`m` is unsigned, so this comparison is always false"
}
"#,
    );
}
