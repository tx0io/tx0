mod common;

use common::example;

#[test]
fn async_promise_executor() {
    example(
        "async-promise-executor",
        r#"
function load(url: string) {
  return new Promise(async (resolve, reject) => { // want "the executor of a promise should not be async"
    resolve(await fetch(url));
  });
}

function guarded(url: string) {
  return new Promise(async (resolve, reject) => {
    try {
      resolve(await fetch(url));
    } catch (error) {
      reject(error);
    }
  });
}

function plain(url: string) {
  return new Promise(resolve => resolve(fetch(url)));
}
"#,
    );
}
