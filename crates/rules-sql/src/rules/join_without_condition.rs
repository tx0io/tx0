use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{
    CROSS_KW, FULL_KW, JOIN_CONDITION, JOIN_EXPR, JOIN_KW, LEFT_KW, NATURAL_KW, RIGHT_KW, USING_CLAUSE,
};

use super::info;
use crate::syntax::{dialect, has_error};

/// `a LEFT JOIN b` without `ON` or `USING`: an outer join needs a condition, and the
/// databases reject one without it. An inner `JOIN` without a condition is rejected too,
/// except by MySQL, which takes it as a cross join: `CROSS JOIN` says that on purpose.
pub(crate) struct JoinWithoutCondition(RuleInfo);

impl JoinWithoutCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "join-without-condition",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a join other than a cross or natural join has no `ON` or `USING` condition",
        ))
    }
}

impl Default for JoinWithoutCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JoinWithoutCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mysql = dialect(cx.tree().root()) == Dialect::MySql;
        for join in cx.nodes_of(JOIN_EXPR) {
            if join.child_token(JOIN_KW).is_none()
                || join.child(JOIN_CONDITION).is_some()
                || join.child(USING_CLAUSE).is_some()
                || join.child_token(CROSS_KW).is_some()
                || join.child_token(NATURAL_KW).is_some()
                || has_error(join)
            {
                continue;
            }
            let outer =
                join.child_token(LEFT_KW).or(join.child_token(RIGHT_KW)).or(join.child_token(FULL_KW));
            if outer.is_none() && mysql {
                continue;
            }
            let Some(keyword) = join.child_token(JOIN_KW) else { continue };
            let span_node = keyword.parent();
            super::report(cx, span_node, "this join has no `ON` or `USING` condition")
                .note("write `CROSS JOIN` if every combination of rows is meant")
                .emit();
        }
    }
}
