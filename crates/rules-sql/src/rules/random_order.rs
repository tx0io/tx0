use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::ORDER_ITEM;

use super::info;
use crate::syntax::call_name;

/// `ORDER BY RANDOM()` or `ORDER BY NEWID()` computes a random value for every row and sorts
/// them all to pick a few, which grows with the table. Sampling (`TABLESAMPLE`) or a random
/// key range avoids the full sort.
pub(crate) struct RandomOrder(RuleInfo);

impl RandomOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "random-order",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "rows are sorted by a random value",
        ))
    }
}

impl Default for RandomOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RandomOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for item in cx.nodes_of(ORDER_ITEM) {
            let Some(call) = item.first_child() else { continue };
            if call_name(call).is_some_and(|n| matches!(n.as_str(), "random" | "rand" | "newid")) {
                super::report(cx, call, "sorting every row by a random value to pick a few").emit();
            }
        }
    }
}
