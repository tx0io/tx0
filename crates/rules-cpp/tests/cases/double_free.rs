use super::common;

use common::example;

#[test]
fn double_free() {
    example(
        "double-free",
        r#"
#include <stdlib.h>
#include <string.h>

void cleanup(void);
void reset(char **pp);

void twice(char *p, char *q, int n)
{
  free(p);
  free(p); // want "`p` is freed a second time"

  free(q);
  memset(&n, 0, sizeof(n));
  free(q); // want "`q` is freed a second time"
}

void fine(char *p, char *q, char *r, char *s, int n)
{
  free(p);
  p = malloc(4);
  free(p);

  free(q);
  cleanup();
  free(q);

  free(r);
  if (n)
    r = NULL;
  free(r);

  free(s);
again:
  free(s);
  if (n--)
    goto again;
}

void through_address(char *p)
{
  char **pp = &p;
  free(p);
  reset(pp);
  free(p);
}

void branches(char *p)
{
  free(p);
#ifdef REALLOC
  p = malloc(1);
#endif
  free(p);
}
"#,
    );
}
