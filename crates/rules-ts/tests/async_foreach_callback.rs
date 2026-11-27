mod common;

use common::example;

#[test]
fn async_foreach_callback() {
    example(
        "async-foreach-callback",
        r#"
async function saveAll(items: string[]) {
  items.forEach(async (item) => { // want "`forEach` does not wait for this async callback"
    await save(item);
  });
  items.forEach(async function (item) { // want "`forEach` does not wait for this async callback"
    await save(item);
  });
  items.forEach((item) => {
    void save(item);
  });
  for (const item of items) {
    await save(item);
  }
}
async function save(item: string) {
  return item;
}
"#,
    );
}
