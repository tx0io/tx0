use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{DELETE_STMT, LIMIT_CLAUSE, ORDER_BY_CLAUSE, TOP_CLAUSE, UPDATE_STMT};
use tx0_syntax::SyntaxNode;

use super::info;

/// `UPDATE ... LIMIT 10` or `DELETE TOP (10) ...` without `ORDER BY` changes whichever rows
/// the database finds first, which differs between runs and between a primary and its
/// replicas.
pub(crate) struct LimitWithoutOrderInChange(RuleInfo);

impl LimitWithoutOrderInChange {
    pub(crate) fn new() -> Self {
        Self(info(
            "limit-without-order-in-change",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `UPDATE` or `DELETE` limits its rows without `ORDER BY`, so which rows change is arbitrary",
        ))
    }
}

impl Default for LimitWithoutOrderInChange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LimitWithoutOrderInChange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let statements: Vec<SyntaxNode<'_>> =
            cx.nodes_of(UPDATE_STMT).chain(cx.nodes_of(DELETE_STMT)).collect();
        for statement in statements {
            let limit = statement.child(LIMIT_CLAUSE).or_else(|| statement.child(TOP_CLAUSE));
            if let Some(limit) = limit
                && statement.child(ORDER_BY_CLAUSE).is_none()
            {
                super::report(cx, limit, "the rows changed are arbitrary without `ORDER BY`").emit();
            }
        }
    }
}
