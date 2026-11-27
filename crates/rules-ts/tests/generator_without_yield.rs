mod common;

use common::example;

#[test]
fn generator_without_yield() {
    example(
        "generator-without-yield",
        r#"
function* ids() { // want "this generator never yields"
  return [1, 2, 3];
}
function* real() {
  yield 1;
}
function* placeholder() {}
class Tree {
  *walk() { // want "this generator never yields"
    const inner = function* () {
      yield 1;
    };
    return inner;
  }
}
"#,
    );
}
