mod common;

use common::example;

#[test]
fn await_plain_value() {
    example(
        "await-plain-value",
        r#"
async function run(a: () => Promise<number>, b: () => Promise<number>) {
  await [a(), b()]; // want "this awaits an array, which is never a promise"
  const n = await 42; // want "this awaits a literal"
  await null;
  await a();
  return n + (await (1 + 2)); // want "this awaits the result of an operator"
}
"#,
    );
}
