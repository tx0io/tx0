mod common;

use common::example;

#[test]
fn read_only_assign() {
    example(
        "read-only-assign",
        r#"
import { count } from "./state";
import * as config from "./config";
import local from "./local";
export function bump(items: number[]) {
  count += 1; // want "`count` is imported and cannot be assigned"
  config.debug = true; // want "`config.debug` belongs to an imported namespace and cannot be assigned"
  local.value = 2;
  const total = 0;
  for (const item of items) {
    total += item; // want "`total` is a constant and cannot be assigned"
  }
  let other = 0;
  other = 1;
  return config.debug && count + total + other;
}
"#,
    );
}
