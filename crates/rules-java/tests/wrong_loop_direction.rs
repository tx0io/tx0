mod common;

use common::example;

#[test]
fn wrong_loop_direction() {
    example(
        "wrong-loop-direction",
        r#"
class Loops {
  void f(int[] items, int n, char[] chars) {
    for (int i = items.length - 1; i >= 0; i++) { // want "`i++` counts up, but `i >= 0` expects `i` to count down"
      items[i] = 0;
    }
    for (int i = 0; i < n; i--) { // want "`i--` counts down, but `i < n` expects `i` to count up"
    }
    for (long i = 10; 0 < i; i += 2) { // want "`i += 2` counts up, but `0 < i` expects `i` to count down"
    }
    for (int i = 0; n > i; --i) { // want "`--i` counts down"
    }
    int k;
    for (k = 0; k < n; k -= 1) { // want "`k -= 1` counts down"
    }
    for (int i = items.length - 1; i >= 0; i--) {
    }
    for (int i = 0; i < n; i++) {
    }
    for (int i = 0; i < n; i--) {
      i += 2;
    }
    for (int i = 0; i < items.length; i += n) {
    }
    for (int i = 0; i < i + n; i--) {
    }
    for (int i = 0; i < n && items[i] > 0; i--) {
    }
    for (char c = 'z'; c >= 'a'; c++) {
    }
    for (int j = 0; k < n; k--) {
    }
  }
}
"#,
    );
}
