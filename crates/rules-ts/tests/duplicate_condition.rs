mod common;

use common::example;

#[test]
fn duplicate_condition() {
    example(
        "duplicate-condition",
        r#"
function grade(score: number, user: { admin: boolean }, poll: () => boolean) {
  if (score > 90) {
    return "a";
  } else if (score > 80) {
    return "b";
  } else if (score > 90) { // want "`score > 90` was already tested"
    return "c";
  }
  if (user.admin) {
    return "admin";
  } else if (poll()) {
    return "polled";
  } else if (poll()) {
    return "again";
  }
  return "none";
}
"#,
    );
}
