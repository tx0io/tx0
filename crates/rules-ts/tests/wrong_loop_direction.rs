mod common;

use common::example;

#[test]
fn wrong_loop_direction() {
    example(
        "wrong-loop-direction",
        r#"
function f(items: number[], n: number) {
  for (let i = items.length - 1; i >= 0; i++) { // want "`i++` counts up, but `i >= 0` expects `i` to count down"
    items[i] = 0;
  }
  for (let i = 0; i < n; i--) { // want "`i--` counts down, but `i < n` expects `i` to count up"
  }
  for (let i = 10; 0 < i; i += 2) { // want "`i += 2` counts up, but `0 < i` expects `i` to count down"
  }
  for (let i = 0; n > i; --i) { // want "`--i` counts down"
  }
  let k;
  for (k = 0; k < n; k -= 1) { // want "`k -= 1` counts down"
  }
  for (let i = items.length - 1; i >= 0; i--) {
  }
  for (let i = 0; i < n; i++) {
  }
  for (let i = 0; i < n; i--) {
    i += 2;
  }
  for (let i = 0; i < n; i--) {
    for (i = 0; i < 1; i++) {
    }
  }
  for (let i = 0; i < items.length; i += n) {
  }
  for (let i = 0; i < n; i -= -1) {
  }
  for (let i = 0; i < i + n; i--) {
  }
  for (let i = 0; i < n && items[i] > 0; i--) {
  }
  for (let j = 0; k < n; k--) {
  }
}
"#,
    );
}
