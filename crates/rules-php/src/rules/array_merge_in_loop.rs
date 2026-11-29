use tx0_php::kind::*;
use tx0_rule::Context;

use super::loops::in_loop;
use crate::syntax::{Call, same_tokens_any_case};

rule! {
    /// `$all = array_merge($all, $rows);` in a loop: every call copies the whole array
    /// built so far, so the loop takes quadratic time in the number of elements. Collect
    /// the parts and merge once after the loop, `array_merge(...$parts)`, or append with
    /// `[]` in the loop.
    ArrayMergeInLoop,
    "array-merge-in-loop",
    Recommended,
    Warning,
    ["performance"],
    "an array is rebuilt with `array_merge` on every iteration of a loop",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("array_merge") {
        return;
    }
    let mut found = Vec::new();
    for assign in cx.nodes_of(ASSIGN_EXPR) {
        let mut children = assign.children();
        let (Some(target), Some(value)) = (children.next(), children.next()) else { continue };
        let Some(call) = Call::of(value) else { continue };
        if !matches!(call.name(), "array_merge" | "array_merge_recursive") {
            continue;
        }
        if call.args().any(|a| same_tokens_any_case(a, target)) && in_loop(assign) {
            found.push((value, call.name().to_owned()));
        }
    }
    for (call, name) in found {
        cx.report(call, format!("`{name}` copies the whole array on every iteration"))
            .note("collect the parts and merge once after the loop")
            .emit();
    }
}
