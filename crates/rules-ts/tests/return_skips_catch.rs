mod common;

use common::example;

#[test]
fn return_skips_catch() {
    example(
        "return-skips-catch",
        r#"
async function fetchUser(id: string) {
  return id;
}
async function load(id: string) {
  try {
    return fetchUser(id); // want "this promise is returned without `await`"
  } catch (e) {
    return null;
  }
}
async function loadAwaited(id: string) {
  try {
    return await fetchUser(id);
  } catch (e) {
    return null;
  }
}
async function plain(id: string) {
  return fetchUser(id);
}
"#,
    );
}
