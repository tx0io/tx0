use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{JOIN_CONDITION, OR_KW};

use super::info;
use crate::syntax::binary;

/// `JOIN b ON a.x = b.x OR a.y = b.y`: an `OR` in a join condition keeps the database from
/// using an index or hash join for either part, so it compares every pair of rows. Two
/// joins combined with `UNION`, or a rewritten model, avoid it.
pub(crate) struct OrInJoinCondition(RuleInfo);

impl OrInJoinCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "or-in-join-condition",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a join condition combines comparisons with `OR`",
        ))
    }
}

impl Default for OrInJoinCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OrInJoinCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for condition in cx.nodes_of(JOIN_CONDITION) {
            let Some(expr) = condition.first_child() else { continue };
            if binary(crate::syntax::unparen(expr)).is_some_and(|b| b.op.kind() == OR_KW) {
                super::report(cx, condition, "`OR` in a join condition keeps indexes from helping").emit();
            }
        }
    }
}
