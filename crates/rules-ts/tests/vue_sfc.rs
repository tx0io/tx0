//! Vue single-file components: the rules run on their script blocks, at the places of the
//! blocks in the file.

mod common;

use common::rule;
use tx0_rule::testing::{Setup, check_example_as, run_as};

fn component(name: &str, path: &str, text: &str) {
    let pack = tx0_ts_rules::vue_pack();
    check_example_as(&pack, rule(name).as_ref(), text, &Setup { path, ..Setup::default() });
}

#[test]
fn rules_see_the_script_setup_block_at_its_place() {
    component(
        "self-assignment",
        "src/components/Counter.vue",
        r#"<template>
  <button @click="count = count">{{ count }}</button>
</template>

<script setup lang="ts">
import { ref } from "vue";

let count = ref(0);
count = count; // want "is assigned to itself"
</script>

<style scoped>
button { color: red; }
</style>
"#,
    );
}

#[test]
fn both_script_blocks_are_one_module() {
    component(
        "self-assignment",
        "src/components/Both.vue",
        r#"<script lang="ts">
export const shared = 1;
let other = 2;
other = other; // want "is assigned to itself"
</script>

<script setup lang="ts">
let local = shared;
local = local; // want "is assigned to itself"
</script>

<template>
  <p>{{ local }}</p>
</template>
"#,
    );
}

#[test]
fn javascript_blocks_and_files_without_script() {
    component(
        "self-assignment",
        "src/components/Plain.vue",
        r#"<template><p>x = x</p></template>
<script>
export default {
  data() {
    let a = 1;
    a = a; // want "is assigned to itself"
    return { a };
  },
};
</script>
"#,
    );
    let pack = tx0_ts_rules::vue_pack();
    let report = run_as(
        &pack,
        rule("self-assignment").as_ref(),
        "<template>\n  <p>{{ a = a }}</p>\n</template>\n",
        &Setup { path: "src/Empty.vue", ..Setup::default() },
    );
    assert!(report.findings.is_empty());
}

#[test]
fn names_the_template_uses_are_not_unused() {
    let pack = tx0_ts_rules::vue_pack();
    for name in ["unused-import", "unused-local", "long-line", "tab-indentation"] {
        assert!(
            !pack.rules.iter().any(|r| r.info().id == format!("tx0/ts:{name}")),
            "{name} runs on components"
        );
    }
    assert!(pack.rules.iter().any(|r| r.info().id == "tx0/ts:self-assignment"));
}
