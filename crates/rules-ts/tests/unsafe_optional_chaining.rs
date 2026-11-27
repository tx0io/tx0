mod common;

use common::example;

#[test]
fn unsafe_optional_chaining() {
    example(
        "unsafe-optional-chaining",
        r#"
function use(user: any, data: any, list: any) {
  (user?.getName)(); // want "`user?.getName` may be `undefined`, which throws when called"
  const all = [...list?.items]; // want "which throws when spread"
  const { id } = data?.user; // want "which throws when destructured"
  for (const x of list?.items) { // want "which throws when iterated"
    all.push(x);
  }
  if ("id" in data?.user) { // want "which throws on the right of `in`"
    return id;
  }
  user?.getName();
  const name = user?.profile.name;
  return (data?.user)?.name ?? name;
}
"#,
    );
}
