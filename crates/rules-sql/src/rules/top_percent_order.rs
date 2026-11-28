use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CREATE_VIEW_STMT, ORDER_BY_CLAUSE, QUERY_SPEC, SELECT_STMT, TOP_CLAUSE};

use super::info;
use crate::syntax::integer;

/// `CREATE VIEW v AS SELECT TOP 100 PERCENT ... ORDER BY x` is accepted by SQL Server, but
/// the optimizer drops both, so the view returns rows in any order. Ordering belongs in
/// the query that reads the view.
pub(crate) struct TopPercentOrder(RuleInfo);

impl TopPercentOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "top-percent-order",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a view orders its rows with `TOP 100 PERCENT ... ORDER BY`, which SQL Server ignores",
        ))
    }
}

impl Default for TopPercentOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TopPercentOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for view in cx.nodes_of(CREATE_VIEW_STMT) {
            let Some(query) = view.child(SELECT_STMT) else { continue };
            let Some(order) = query.child(ORDER_BY_CLAUSE) else { continue };
            let Some(top) = query.child(QUERY_SPEC).and_then(|s| s.child(TOP_CLAUSE)) else { continue };
            let hundred = top
                .children()
                .any(|c| integer(c) == Some(100) || c.first_child().is_some_and(|i| integer(i) == Some(100)));
            let percent = top.child_tokens().any(|t| t.text().eq_ignore_ascii_case(b"percent"));
            if hundred && percent {
                super::report(cx, order, "the view's order is ignored; order the query that reads it").emit();
            }
        }
    }
}
