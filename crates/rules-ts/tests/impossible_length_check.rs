mod common;

use common::example;

#[test]
fn impossible_length_check() {
    example(
        "impossible-length-check",
        r#"
function check(items: string[], seen: Set<string>) {
  if (items.length >= 0) { // want "`items.length >= 0` is always true"
    return 1;
  }
  if (0 <= seen.size) { // want "`0 <= seen.size` is always true"
    return 2;
  }
  return items.length > 0 && seen.size === 0;
}
"#,
    );
}
