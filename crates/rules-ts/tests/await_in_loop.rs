mod common;

use common::example;

#[test]
fn await_in_loop() {
    example(
        "await-in-loop",
        r#"
async function fetchAll(urls: string[], poll: () => Promise<boolean>) {
  const results = [];
  for (const url of urls) {
    results.push(await fetch(url)); // want "this `await` waits for each iteration"
  }
  for (const url of await list()) {
    console.log(url);
  }
  for (let i = await count(); i < urls.length; i++) {
    await fetch(urls[i]); // want "this `await` waits for each iteration"
  }
  while (!(await poll())) {
    await sleep(10);
  }
  for (const url of urls) {
    if (await fetch(url)) {
      break;
    }
  }
  for await (const chunk of stream()) {
    await write(chunk);
  }
  for (const url of urls) {
    setTimeout(async () => { await fetch(url); });
  }
  return results;
}

declare function list(): Promise<string[]>;
declare function count(): Promise<number>;
declare function sleep(ms: number): Promise<void>;
declare function stream(): AsyncIterable<string>;
declare function write(chunk: string): Promise<void>;
"#,
    );
}
