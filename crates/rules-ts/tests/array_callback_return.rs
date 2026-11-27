mod common;

use common::example;

#[test]
fn array_callback_return() {
    example(
        "array-callback-return",
        r#"
function names(users: { name: string }[], log: (x: unknown) => void) {
  const all = users.map(user => { // want "this callback of `map` never returns a value"
    user.name.trim();
  });
  const admins = users.filter(function (user) { // want "this callback of `filter` never returns a value"
    log(user);
  });
  users.map(user => {
    log(user);
  });
  const empty = users.map(() => {});
  const some = users.map(user => {
    if (user.name) {
      return user.name;
    }
  });
  const sorted = users.sort((a, b) => a.name.localeCompare(b.name));
  const copies = Array.from(users, user => { // want "this callback of `from` never returns a value"
    log(user);
  });
  const promises = users.map(async user => {
    await log(user);
  });
  return [all, admins, empty, some, sorted, copies, promises];
}
"#,
    );
}
