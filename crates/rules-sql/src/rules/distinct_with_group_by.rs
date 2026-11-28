use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{DISTINCT_KW, GROUP_BY_CLAUSE, QUERY_SPEC};

use super::info;

/// `SELECT DISTINCT ... GROUP BY ...`: grouping already returns one row per group, so
/// `DISTINCT` usually removes nothing and only costs another pass.
pub(crate) struct DistinctWithGroupBy(RuleInfo);

impl DistinctWithGroupBy {
    pub(crate) fn new() -> Self {
        Self(info(
            "distinct-with-group-by",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a grouped query also removes duplicates with `DISTINCT`",
        ))
    }
}

impl Default for DistinctWithGroupBy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DistinctWithGroupBy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for spec in cx.nodes_of(QUERY_SPEC) {
            if spec.child(GROUP_BY_CLAUSE).is_some()
                && let Some(distinct) = spec.child_token(DISTINCT_KW)
            {
                super::report_token(cx, distinct, "`DISTINCT` on a grouped query rarely removes anything")
                    .emit();
            }
        }
    }
}
