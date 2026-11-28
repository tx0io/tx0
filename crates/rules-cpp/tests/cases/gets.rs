use super::common;

use common::example;

#[test]
fn gets() {
    example(
        "gets",
        r#"
#include <stdio.h>

int read_line(char *buf, int size)
{
  if (gets(buf) == NULL) // want "`gets` cannot know the size of the buffer it fills"
    return -1;
  return fgets(buf, size, stdin) != NULL;
}
"#,
    );
}

#[test]
fn a_gets_of_the_file_is_left_alone() {
    example(
        "gets",
        r"
static char *gets(char *buf)
{
  return buf;
}

char *read_line(char *buf)
{
  return gets(buf);
}
",
    );
}
