use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.sorted().first()` sorts the whole collection, in O(n log n) time and with a copy,
/// to find the smallest element, which `min()` finds in one pass. The same holds for
/// `sortedBy { }` with `minBy { }`, and for the last element with `max`.
pub(crate) struct SortForExtreme(RuleInfo);

impl SortForExtreme {
    pub(crate) fn new() -> Self {
        Self(info(
            "sort-to-take-one",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a collection is sorted only to take its first or last element",
        ))
    }
}

impl Default for SortForExtreme {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SortForExtreme {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(take) = call.name() else { continue };
            if !matches!(take, "first" | "last" | "firstOrNull" | "lastOrNull")
                || call.arg_count() != 0
                || !call.lambdas().is_empty()
            {
                continue;
            }
            let Some(sort) = call.receiver().and_then(Call::of) else { continue };
            let Some(sorted) = sort.name() else { continue };
            if !matches!(sorted, "sorted" | "sortedDescending" | "sortedBy" | "sortedByDescending")
                || sort.arg_count() != 0
            {
                continue;
            }
            cx.report(node, format!("`{sorted}()` sorts everything to take one element with `{take}()`"))
                .note("`min`, `max`, `minBy` and `maxBy` find it in one pass")
                .emit();
        }
    }
}
