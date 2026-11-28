use super::common;

use common::example;

#[test]
fn memset_swapped() {
    example(
        "memset-swapped",
        r#"
#include <string.h>

void clear(char *p, int n)
{
  memset(p, n, 0); // want "`memset` writes zero bytes here; `n` looks like the length"
  memset(p, sizeof(*p), 0); // want "`sizeof(*p)` looks like the length"
  memset(p, 0, n);
  memset(p, 0, 0);
  memset(p, 'x', n);
}
"#,
    );
}

use super::fixes;

#[test]
fn memset_swapped_fix() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "void f(char *p, int n)\n{\n  memset(p, n, 0);\n}\n";
    let (out, applicabilities) = fixes::fixed("memset-swapped", text);
    assert_eq!(out, "void f(char *p, int n)\n{\n  memset(p, 0, n);\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
