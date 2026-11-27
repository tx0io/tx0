mod common;

use common::example;

#[test]
fn foreach_result_used() {
    example(
        "foreach-result-used",
        r#"
function names(users: { name: string }[]) {
  const all = users.forEach((u) => u.name); // want "`forEach` returns `undefined`, which is stored here"
  let last;
  last = users.forEach((u) => u.name); // want "`forEach` returns `undefined`, which is assigned here"
  users.forEach((u) => console.log(u.name));
  return [all, last];
}
function done(users: string[]) {
  return users.forEach((u) => console.log(u));
}
"#,
    );
}
