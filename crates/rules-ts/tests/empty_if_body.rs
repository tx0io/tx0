mod common;

use common::example;

#[test]
fn empty_if_body() {
    example(
        "empty-if-body",
        r#"
export function grant(user: { admin: boolean }, run: () => void) {
  if (user.admin); // want "this `;` is the whole branch"
  run();
  if (user.admin) {
    run();
  }
  if (user.admin) ; else run();
  if (user.admin) run(); else; // want "this `;` is the whole branch"
  run();
}
"#,
    );
}
