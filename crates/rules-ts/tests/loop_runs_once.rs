mod common;

use common::example;

#[test]
fn loop_runs_once() {
    example(
        "loop-runs-once",
        r#"
export function first(items: { ok: boolean }[]) {
  for (let i = 0; i < items.length; i++) { // want "this loop leaves on its first pass and never repeats"
    if (items[i].ok) {
      return items[i];
    }
    return null;
  }
  for (const key in items) {
    return key;
  }
  for (let i = 0; i < items.length; i++) {
    if (!items[i].ok) {
      continue;
    }
    return items[i];
  }
  return undefined;
}
"#,
    );
}
