use super::common;

use common::example;

#[test]
fn strncat_size() {
    example(
        "strncat-size",
        r#"
#include <string.h>

void append(char *out, const char *s)
{
  char buf[64];
  buf[0] = 0;
  strncat(buf, s, sizeof(buf)); // want "`strncat` can append `sizeof(buf)` characters after those already in `buf`"
  strncat(buf, s, sizeof buf); // want "can append `sizeof(buf)` characters"
  strncat(buf, s, sizeof(buf) - 1);
  strncat(buf, s, sizeof(buf) - strlen(buf) - 1);
  strncat(out, s, sizeof(buf));
}
"#,
    );
}
