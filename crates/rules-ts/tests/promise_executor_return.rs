mod common;

use common::example;

#[test]
fn promise_executor_return() {
    example(
        "promise-executor-return",
        r#"
function wait(cache: Map<string, number>, key: string) {
  return new Promise((resolve, reject) => {
    if (key === "") {
      return reject(new Error("empty key"));
    }
    return cache.get(key); // want "returning from a promise executor does not resolve the promise"
  });
}
function load(cache: Map<string, number>, key: string) {
  return new Promise((resolve) => {
    if (cache.has(key)) {
      return resolve(cache.get(key));
    }
    return setTimeout(() => resolve(0), 10);
  });
}
function delay(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
"#,
    );
}
