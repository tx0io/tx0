mod common;

use common::example;

#[test]
fn empty_block() {
    example(
        "empty-block",
        r#"
function run(ready: boolean, items: number[]) {
  if (ready) {} // want "this branch is empty"
  if (ready) {
    start();
  } else {} // want "this branch is empty"
  try {} finally { // want "this `try` block is empty"
    stop();
  }
  if (ready) { /* nothing to do yet */ }
  for (const item of items) {}
  while (ready) {}
  switch (items.length) {} // want "this `switch` has no cases"
}
function start() {}
function stop() {}
class Registry {
  static {} // want "this static block is empty"
}
"#,
    );
}
