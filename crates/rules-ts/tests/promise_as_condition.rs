mod common;

use common::example;

#[test]
fn promise_as_condition() {
    example(
        "promise-as-condition",
        r#"
async function isAllowed(user: string) {
  return user !== "";
}
async function check(user: string) {
  if (isAllowed(user)) { // want "this async call gives a promise, which is always true here"
    return 1;
  }
  while (!isAllowed(user) && user) { // want "this async call gives a promise"
    break;
  }
  const label = isAllowed(user) ? "yes" : "no"; // want "this async call gives a promise"
  if (await isAllowed(user)) {
    return 2;
  }
  return label;
}
"#,
    );
}
