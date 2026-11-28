use crate::syntax::{Call, calls_named, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `OrderBy(k).Reverse()` sorts and then buffers the whole result again to reverse it.
/// `OrderByDescending(k)` sorts in the wanted order directly.
pub(crate) struct SortThenReverse(RuleInfo);

impl SortThenReverse {
    pub(crate) fn new() -> Self {
        Self(info(
            "sort-then-reverse",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a sequence is sorted with `OrderBy` and then reversed, which `OrderByDescending` does in one pass",
        ))
    }
}

impl Default for SortThenReverse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SortThenReverse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Reverse"]) {
            if call.arg_count() != 0 {
                continue;
            }
            let Some(inner) = call.receiver.map(unparen).and_then(Call::of) else { continue };
            if inner.named("OrderBy") || inner.named("ThenBy") {
                cx.report(call.node, "the sorted sequence is reversed afterwards")
                    .note("sort with `OrderByDescending`")
                    .emit();
            }
        }
    }
}
