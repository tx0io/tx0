use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{DISTINCT_KW, EXISTS_EXPR, IN_EXPR, QUERY_SPEC, SELECT_STMT, SUBQUERY};

use super::info;

/// `x IN (SELECT DISTINCT y ...)` and `EXISTS (SELECT DISTINCT ...)`: the test does not care
/// about duplicates, so `DISTINCT` only asks the database for a sort or hash it does not
/// need.
pub(crate) struct DistinctInSubquery(RuleInfo);

impl DistinctInSubquery {
    pub(crate) fn new() -> Self {
        Self(info(
            "distinct-in-subquery",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a subquery of `IN` or `EXISTS` removes duplicates that do not matter",
        ))
    }
}

impl Default for DistinctInSubquery {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DistinctInSubquery {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for sub in cx.nodes_of(SUBQUERY) {
            if !sub.parent().is_some_and(|p| p.kind() == IN_EXPR || p.kind() == EXISTS_EXPR) {
                continue;
            }
            let Some(spec) = sub.child(SELECT_STMT).and_then(|s| s.child(QUERY_SPEC)) else { continue };
            if let Some(distinct) = spec.child_token(DISTINCT_KW) {
                super::report_token(cx, distinct, "`DISTINCT` is not needed for `IN` or `EXISTS`").emit();
            }
        }
    }
}
