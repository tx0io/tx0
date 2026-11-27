mod common;

use common::example;

#[test]
fn unawaited_async_call() {
    example(
        "unawaited-async-call",
        r#"
async function save(item: string) {
  return item;
}
const store = async (item: string) => item;
class Sync {
  async push() {
    return 1;
  }
  async run(item: string) {
    save(item); // want "this async call is not awaited"
    store(item); // want "this async call is not awaited"
    this.push(); // want "this async call is not awaited"
    await save(item);
    void save(item);
  }
  start(item: string) {
    save(item);
  }
}
"#,
    );
}
