use super::common;

use common::example;

#[test]
fn malloc_strlen() {
    example(
        "malloc-strlen",
        r#"
#include <stdlib.h>
#include <string.h>

char *copy(const char *s)
{
  char *p = malloc(strlen(s)); // want "`strlen(s)` leaves no room for the terminating zero"
  char *q = malloc(strlen(s) + 1);
  char *r = malloc((strlen(s))); // want "leaves no room for the terminating zero"
  free(q);
  free(r);
  return p;
}
"#,
    );
}
