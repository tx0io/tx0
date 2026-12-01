mod common;

use common::example;

#[test]
fn contradictory_range_test() {
    example(
        "contradictory-range-test",
        r#"
export function f(n: number, kind: string, o: { size: number }) {
  if (n > 10 && n < 5) { // want "no value passes both this test and an earlier one"
    return 1;
  }
  if (n >= 3 && n < 3) { // want "no value passes both"
    return 2;
  }
  if (kind === "a" && kind === "b") { // want "no value passes both"
    return 3;
  }
  if (o.size === 1 && n > 0 && o.size > 1) { // want "no value passes both"
    return 4;
  }
  if (0 > n && n > 0) { // want "no value passes both"
    return 5;
  }
  if (n >= 3 && n <= 3) {
    return 6;
  }
  if (n > 0 && n < 10) {
    return 7;
  }
  if (kind === "a" && n === 2) {
    return 8;
  }
  if (next() > 1 && next() < 0) {
    return 9;
  }
  return n == 1 && n == 2 ? 10 : 0;
}
declare function next(): number;
"#,
    );
}
