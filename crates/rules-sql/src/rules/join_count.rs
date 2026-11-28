use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{FROM_CLAUSE, JOIN_EXPR, QUERY_SPEC};

use super::info_with;

/// A query that joins many tables is hard to understand and to tune; views or common
/// table expressions name its parts. The maximum number of joins in one `FROM` is the
/// parameter `max`, 10 by default.
pub(crate) struct JoinCount(RuleInfo);

impl JoinCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "join-count",
            Tier::Strict,
            &["maintainability"],
            "a query joins more tables than the configured maximum",
            &[("max", 10, "the most joins in one FROM clause")],
        ))
    }
}

impl Default for JoinCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JoinCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for from in cx.nodes_of(FROM_CLAUSE) {
            let joins = from
                .descendants()
                .filter(|n| {
                    n.kind() == JOIN_EXPR
                        && n.ancestors().take_while(|a| *a != from).all(|a| a.kind() != QUERY_SPEC)
                })
                .count();
            if i64::try_from(joins).unwrap_or(i64::MAX) > max {
                super::report(cx, from, format!("this query has {joins} joins, more than {max}")).emit();
            }
        }
    }
}
