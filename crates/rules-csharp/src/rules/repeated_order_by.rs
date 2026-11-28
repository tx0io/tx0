use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls_named};

/// `items.OrderBy(a => a.Name).OrderBy(a => a.Age)` sorts by age only: the second sort
/// replaces the first. `ThenBy` sorts by age within equal names.
pub(crate) struct RepeatedOrderBy(RuleInfo);

impl RepeatedOrderBy {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-order-by",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`OrderBy` follows `OrderBy`, which discards the first ordering",
        ))
    }
}

impl Default for RepeatedOrderBy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedOrderBy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const SORTS: [&str; 2] = ["OrderBy", "OrderByDescending"];
        for call in calls_named(cx, &SORTS) {
            let Some(inner) = call.receiver.and_then(Call::of) else { continue };
            if SORTS.iter().any(|s| inner.named(s)) {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`{name}` after an ordering discards it"))
                    .note("use `ThenBy` or `ThenByDescending` to sort within it")
                    .emit();
            }
        }
    }
}
