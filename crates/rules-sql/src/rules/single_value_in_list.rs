use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXPR_LIST, IN_EXPR};

use super::info;

/// `x IN (5)` with one value is `x = 5` written as a list.
pub(crate) struct SingleValueInList(RuleInfo);

impl SingleValueInList {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-value-in-list",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `IN` list holds a single value",
        ))
    }
}

impl Default for SingleValueInList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleValueInList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IN_EXPR) {
            let Some(list) = node.child(EXPR_LIST) else { continue };
            if list.children().count() == 1 {
                super::report(cx, node, "an `IN` list with one value; use `=` or `<>`").emit();
            }
        }
    }
}
