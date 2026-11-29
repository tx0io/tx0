use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    EXISTS_EXPR, GROUP_BY_CLAUSE, HAVING_CLAUSE, QUERY_SPEC, SELECT_ITEM, SELECT_LIST, SELECT_STMT, SUBQUERY,
};

use super::info;
use crate::syntax::{is_aggregate_call, unparen};

/// `EXISTS (SELECT COUNT(*) FROM t WHERE ...)` is always true: an aggregate without `GROUP
/// BY` returns one row even when no row matches, with a count of zero. The test meant to
/// ask whether rows exist should select the rows.
pub(crate) struct CountInExists(RuleInfo);

impl CountInExists {
    pub(crate) fn new() -> Self {
        Self(info(
            "count-in-exists",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`EXISTS` tests a query that aggregates without grouping, which always returns a row",
        ))
    }
}

impl Default for CountInExists {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CountInExists {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for exists in cx.nodes_of(EXISTS_EXPR) {
            let Some(statement) = exists.child(SUBQUERY).and_then(|s| s.child(SELECT_STMT)) else { continue };
            let Some(spec) = statement.child(QUERY_SPEC) else { continue };
            if spec.child(GROUP_BY_CLAUSE).is_some() || spec.child(HAVING_CLAUSE).is_some() {
                continue;
            }
            let Some(list) = spec.child(SELECT_LIST) else { continue };
            let items: Vec<_> = list.children().filter(|i| i.kind() == SELECT_ITEM).collect();
            if items.is_empty()
                || !items.iter().all(|i| i.first_child().map(unparen).is_some_and(is_aggregate_call))
            {
                continue;
            }
            super::report(
                cx,
                exists,
                "this `EXISTS` is always true: an aggregate without `GROUP BY` returns a row",
            )
            .emit();
        }
    }
}
