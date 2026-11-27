mod common;

use common::example;

#[test]
fn template_in_string() {
    example(
        "template-in-string",
        r#"
function greet(name: string, user: { id: number }) {
  const a = "Hello ${name}"; // want "this string contains a placeholder that is not replaced"
  const b = 'User ${user.id}'; // want "this string contains a placeholder"
  const c = `Hello ${name}`;
  const d = "costs $5 {total}";
  return [a, b, c, d];
}
"#,
    );
}
