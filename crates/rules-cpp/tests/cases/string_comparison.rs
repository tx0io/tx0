use super::common;

use common::example;

#[test]
fn string_comparison() {
    example(
        "string-comparison",
        r#"
#include <string.h>

int matches(const char *s, char *arg, char given[])
{
  char a[8];
  char b[8];
  int r = 0;
  if (s == "yes") // want "compares addresses, not characters"
    r++;
  if ("no" != arg) // want "compares addresses"
    r++;
  if (s == "multi" "part") // want "compares addresses"
    r++;
  if (a == b) // want "the arrays are compared by their addresses, not their contents"
    r++;
  if (strcmp(s, "yes") == 0)
    r++;
  if (s == arg || a == given)
    r++;
  if (s[0] == 'y')
    r++;
  return r;
}

bool named(const std::string &name, std::string_view kind, const char *other)
{
  return name == "match" || kind == "full" || other == name;
}
"#,
    );
}
