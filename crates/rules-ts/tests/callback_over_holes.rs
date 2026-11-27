mod common;

use common::example;

#[test]
fn callback_over_holes() {
    example(
        "callback-over-holes",
        r#"
function indexes(n: number) {
  const a = new Array(n).map((_, i) => i); // want "`map` skips the empty slots that `Array(n)` creates"
  const b = Array(3).forEach((x) => x); // want "`forEach` skips the empty slots"
  const c = new Array(n).fill(0).map((_, i) => i);
  const d = Array.from({ length: n }, (_, i) => i);
  const e = new Array("a").map((x) => x);
  return [a, b, c, d, e];
}
"#,
    );
}
