mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability;

#[test]
fn loop_index_past_end() {
    example(
        "loop-index-past-end",
        r#"
export function sum(items: { price: number }[], a: number[], b: number[], s: string) {
  let total = 0;
  for (let i = 0; i <= items.length; i++) { // want "reads the element there, past the end"
    total += items[i].price;
  }
  for (let i = 0; a.length >= i; ++i) { // want "past the end"
    if (!Object.is(a[i], b[i])) {
      return false;
    }
  }
  for (let i = 0; i <= s.length; i++) {
    if (i === s.length || s[i] === ",") {
      total++;
    }
  }
  for (let i = 0; i <= s.length; i++) {
    if (!s[i]) {
      break;
    }
  }
  for (let i = 0; i <= s.length; i++) {
    const char = s[i];
    if (char != null) {
      total++;
    }
  }
  for (let i = 0; i <= a.length; i++) { // want "past the end"
    const item = a[i];
    total += item;
  }
  for (let i = 0; i <= a.length; i++) {
    b[i] = a[i] ?? 0;
  }
  for (let i = 0; i <= a.length; i++) {
    a[i] = 0;
  }
  for (let i = 0; i < a.length; i++) {
    total += a[i];
  }
  for (let i = 0; i <= a.length; i += 2) {
    total += a[i];
  }
  for (let i = 0; i <= a.length; i++) {
    total += b[i];
  }
  return total;
}
"#,
    );
}

#[test]
fn the_fix_stops_before_the_length() {
    let (out, applicabilities) =
        fixes::fixed("loop-index-past-end", "for (let i = 0; i <= a.length; i++) {\n  f(a[i]);\n}\n");
    assert_eq!(
        (out.as_str(), applicabilities),
        ("for (let i = 0; i < a.length; i++) {\n  f(a[i]);\n}\n", vec![Applicability::Unsafe])
    );
}
