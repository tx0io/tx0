mod common;

use common::example;

#[test]
fn identical_operands() {
    example(
        "identical-operands",
        r#"
function check(a: number, b: number, item: { start: number }, items: number[], next: () => number) {
  if (item.start < item.start) { // want "both operands of `<` are `item.start`"
    return 1;
  }
  const flag = a > 0 || a > 0; // want "both operands of `||` are `a > 0`"
  const mixed = items[0] - items[0]; // want "both operands of `-` are `items[0]`"
  const index = a + b % b; // want "both operands of `%` are `b`"
  const ok = a === a || a + a || a * a || (a & a) || (a | a);
  const calls = next() < next() || 1 < 1 || a < b;
  expect(a <= a).toBe(true);
  assert(!(b > b));
  return flag && mixed && index && ok && calls;
}
"#,
    );
}

#[test]
fn identical_operands_with_effects() {
    example(
        "identical-operands",
        r#"
function step(i: number, o: { a?: number }, s: string) {
  const counted = i++ < i++ || --i > --i;
  const deleted = delete o.a && delete o.a;
  const matched = /a/.source < /a/.source;
  const negated = -i < -i; // want "both operands of `<` are `-i`"
  const words = !s && !s; // want "both operands of `&&` are `!s`"
  return counted || deleted || matched || negated || words;
}
"#,
    );
}
