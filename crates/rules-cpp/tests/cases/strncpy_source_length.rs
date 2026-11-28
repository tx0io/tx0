use super::common;

use common::example;

#[test]
fn strncpy_source_length() {
    example(
        "strncpy-source-length",
        r#"
#include <string.h>

void copy(char *dst, const char *src, size_t size)
{
  strncpy(dst, src, strlen(src)); // want "the limit is the length of the source `src`"
  strncpy(dst, src, size);
  strncpy(dst, src, strlen(dst));
  strncpy(dst, src, strlen(src) + 1);
}
"#,
    );
}
