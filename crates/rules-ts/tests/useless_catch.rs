mod common;

use common::example;

#[test]
fn useless_catch() {
    example(
        "useless-catch",
        r#"
async function load(id: string) {
  try {
    return await fetch(id);
  } catch (error) {
    throw error; // want "this `catch` only throws `error` again"
  }
}
async function save(id: string) {
  try {
    return await fetch(id);
  } catch (error) {
    throw new Error("cannot save " + id);
  } finally {
    done();
  }
}
function done() {}
"#,
    );
}
