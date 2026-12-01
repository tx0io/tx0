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

#[test]
fn unused_import_in_a_type_query_of_a_type_argument() {
    example(
        "unused-import",
        r#"
import type DialogBox from "./DialogBox.vue";
import type MessageToaster from "./MessageToaster.vue";
import { ref } from "vue";
export const dialog = ref<InstanceType<typeof DialogBox>>();
let toaster: InstanceType<typeof MessageToaster> | null = null;
export function show() {
  return toaster;
}
"#,
    );
}

