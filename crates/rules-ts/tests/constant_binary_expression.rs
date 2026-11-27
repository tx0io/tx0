mod common;

use common::example;

#[test]
fn constant_binary_expression() {
    example(
        "constant-binary-expression",
        r#"
function check(options: object | undefined, value: unknown, count: number) {
  const a = {} ?? options; // want "`{}` is never null or undefined"
  const b = count + 1 ?? 0; // want "`count + 1` is never null or undefined"
  const c = null ?? value; // want "`null` is always null or undefined"
  const d = value === []; // want "`[]` creates a new value, so this comparison is always false"
  const e = {} !== value; // want "`{}` creates a new value, so this comparison is always true"
  const fine = options ?? {} ?? value;
  const loose = value == [];
  return [a, b, c, d, e, fine, loose, (value ?? 1) && count];
}
"#,
    );
}
