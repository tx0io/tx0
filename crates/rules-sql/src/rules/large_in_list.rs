use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXPR_LIST, IN_EXPR};

use super::info_with;

/// An `IN` list with hundreds of literals is slow to parse and plan, and is usually data
/// that belongs in a table or a parameter array. The maximum is the parameter `max`, 200
/// by default.
pub(crate) struct LargeInList(RuleInfo);

impl LargeInList {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "large-in-list",
            Tier::Strict,
            &["performance"],
            "an `IN` list holds more values than the configured maximum",
            &[("max", 200, "the most values an IN list may hold")],
        ))
    }
}

impl Default for LargeInList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LargeInList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for node in cx.nodes_of(IN_EXPR) {
            let Some(list) = node.child(EXPR_LIST) else { continue };
            let count = list.children().count();
            if i64::try_from(count).unwrap_or(i64::MAX) > max {
                super::report(cx, node, format!("this `IN` list holds {count} values, more than {max}"))
                    .emit();
            }
        }
    }
}
