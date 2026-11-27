mod common;

use common::example;

#[test]
fn unused_import() {
    example(
        "unused-import",
        r#"
import { debounce, throttle } from "lodash"; // want "`debounce` is imported but never used"
import type { Config } from "./config";
import * as path from "path"; // want "`path` is imported but never used"
import { defaults } from "./defaults";
export type Defaults = typeof defaults;
export function run(config: Config) {
  return throttle(() => config, 10);
}
"#,
    );
}
