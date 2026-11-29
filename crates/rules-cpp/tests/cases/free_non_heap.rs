use super::common;

use common::example;

#[test]
fn free_non_heap() {
    example(
        "free-non-heap",
        r#"
#include <stdlib.h>

struct item {
  char name[16];
  char *data;
};

static char table[64];

void release(struct item *it, char *p, char param[8])
{
  struct item local;
  char buf[32];
  free(&local); // want "`free` is given the address of `local`, which was not allocated with `malloc`"
  free(buf); // want "`free` is given the array `buf`"
  free(table); // want "`free` is given the array `table`"
  free(&buf[0]); // want "`free` is given the address of `buf`"
  free(&local.name); // want "`free` is given the address of `local`"
  free("constant"); // want "`free` is given a string literal"
  free(&p); // want "`free` is given the address of `p`"
  free(p);
  free(it->data);
  free(&p[0]);
  free(param);
  free(it->name);
}
"#,
    );
}
