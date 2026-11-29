use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXISTS_EXPR, LIMIT_CLAUSE, ORDER_BY_CLAUSE, QUERY_SPEC, SELECT_STMT, TOP_CLAUSE};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::integer;

/// `SELECT ... LIMIT 10` or `SELECT TOP 10 ...` without `ORDER BY` returns whichever rows
/// the database finds first, which can change from run to run. A single row taken to test
/// for existence is left alone.
pub(crate) struct LimitWithoutOrder(RuleInfo);

impl LimitWithoutOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "limit-without-order",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a query limits its rows without `ORDER BY`, so which rows it returns is arbitrary",
        ))
    }
}

impl Default for LimitWithoutOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LimitWithoutOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(SELECT_STMT) {
            if statement.child(ORDER_BY_CLAUSE).is_some()
                || statement.ancestors().any(|a| a.kind() == EXISTS_EXPR)
            {
                continue;
            }
            let limit: Option<SyntaxNode<'_>> = statement
                .child(LIMIT_CLAUSE)
                .or_else(|| statement.child(QUERY_SPEC).and_then(|s| s.child(TOP_CLAUSE)));
            let Some(limit) = limit else { continue };
            let one = limit
                .children()
                .any(|c| integer(c) == Some(1) || integer(c.first_child().unwrap_or(c)) == Some(1));
            if !one {
                super::report(cx, limit, "without `ORDER BY` the rows kept are arbitrary").emit();
            }
        }
    }
}
