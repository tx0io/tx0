mod common;

use common::example;

#[test]
fn empty_parameter_list() {
    example(
        "empty-parameter-list",
        r#"
int declared();

int count() // want "`count` is defined with `()` instead of `(void)`"
{
  return 0;
}

static int (*pick())(int) // want "`pick` is defined with `()` instead of `(void)`"
{
  return 0;
}

int none(void)
{
  return declared();
}

int old(a)
  int a;
{
  return a;
}
"#,
    );
}

mod fixes;

#[test]
fn empty_parameter_list_fix() {
    use tx0_diagnostics::Applicability::Unsafe;
    let (out, applicabilities) = fixes::fixed("empty-parameter-list", "int main()\n{\n  return 0;\n}\n");
    assert_eq!(out, "int main(void)\n{\n  return 0;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
