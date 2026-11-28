use super::common;

use common::example;

#[test]
fn sizeof_pointer_length() {
    example(
        "sizeof-pointer-length",
        r#"
#include <stdio.h>
#include <string.h>

struct conf {
  int a;
  int b;
};

void reset(struct conf *c, char *name, const char *src, char **list, void *raw, int n)
{
  char buf[32];
  memset(c, 0, sizeof(c)); // want "`sizeof(c)` is the size of the pointer, not of what `c` points to"
  memcpy(name, src, sizeof name); // want "`sizeof(name)` is the size of the pointer"
  snprintf(name, sizeof(name), "%d", n); // want "`sizeof(name)` is the size of the pointer"
  memset(raw, 0, sizeof(raw)); // want "`sizeof(raw)` is the size of the pointer"
  memset(c, 0, sizeof(*c));
  memset(buf, 0, sizeof(buf));
  memset(list, 0, sizeof(list));
  memcpy(&c, &raw, sizeof(c));
  memset(name, 0, sizeof(src));
  strncpy(buf, src, sizeof(buf));
}
"#,
    );
}

#[test]
fn functions_of_the_file_are_left_alone() {
    example(
        "sizeof-pointer-length",
        r"
#define memset my_memset

void f(char *p)
{
  memset(p, 0, sizeof(p));
}
",
    );
}
