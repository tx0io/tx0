mod common;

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

void paths(char *q, char *r, char *s, int n)
{
  free(q);
  cleanup();
  free(q); // want "`q` is freed a second time"

  free(r);
  if (n)
    r = NULL;
  free(r); // want "`r` is freed a second time"

  free(s);
again:
  free(s); // want "`s` is freed a second time"
  if (n--)
    goto again;
}

void fine(char *p, char *t, int n)
{
  free(p);
  p = malloc(4);
  free(p);

  if (n)
    free(t);
  if (!n)
    free(t);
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
