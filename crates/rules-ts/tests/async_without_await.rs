mod common;

use common::example;

#[test]
fn async_without_await() {
    example(
        "async-without-await",
        r#"
async function total(items: number[]) { // want "this async function never awaits"
  return items.length;
}
async function load(id: string) {
  return await fetch(id);
}
async function stub() {}
const quick = async (x: number) => x; // want "this async function never awaits"
const awaited = async (x: Promise<number>) => await x;
class Store {
  async read() { // want "this async function never awaits"
    const inner = async () => {
      await fetch("x");
    };
    return inner;
  }
}
"#,
    );
}
