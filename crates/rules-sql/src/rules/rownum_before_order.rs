use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{NAME_REF, ORDER_BY_CLAUSE, QUERY_SPEC, SELECT_STMT, WHERE_CLAUSE};

use super::info;

/// `SELECT ... WHERE ROWNUM <= 10 ORDER BY x`: Oracle numbers the rows as it finds them,
/// before sorting, so the query returns ten arbitrary rows in order, not the first ten in
/// order. The sort belongs in a subquery, or `FETCH FIRST` does both.
pub(crate) struct RownumBeforeOrder(RuleInfo);

impl RownumBeforeOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "rownum-before-order",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`ROWNUM` limits rows in the same query that sorts them, so the limit applies before the sort",
        ))
    }
}

impl Default for RownumBeforeOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RownumBeforeOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(SELECT_STMT) {
            let Some(order) = statement.child(ORDER_BY_CLAUSE) else { continue };
            let Some(spec) = statement.child(QUERY_SPEC) else { continue };
            let Some(clause) = spec.child(WHERE_CLAUSE) else { continue };
            let rownum = clause
                .descendants()
                .find(|n| n.kind() == NAME_REF && n.text().eq_ignore_ascii_case(b"rownum"));
            if let Some(rownum) = rownum
                && rownum.ancestors().take_while(|a| *a != clause).all(|a| a.kind() != SELECT_STMT)
            {
                super::report(cx, rownum, "`ROWNUM` is assigned before the rows are sorted")
                    .label(order, "the sort happens after the limit")
                    .emit();
            }
        }
    }
}
