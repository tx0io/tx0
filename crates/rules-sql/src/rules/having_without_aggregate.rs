use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::HAVING_CLAUSE;

use super::info;
use crate::syntax::contains_aggregate;

/// A `HAVING` condition without an aggregate filters rows that `WHERE` could have removed
/// before grouping, which saves the grouping work.
pub(crate) struct HavingWithoutAggregate(RuleInfo);

impl HavingWithoutAggregate {
    pub(crate) fn new() -> Self {
        Self(info(
            "having-without-aggregate",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a `HAVING` condition uses no aggregate and belongs in `WHERE`",
        ))
    }
}

impl Default for HavingWithoutAggregate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HavingWithoutAggregate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for having in cx.nodes_of(HAVING_CLAUSE) {
            let Some(condition) = having.first_child() else { continue };
            if !contains_aggregate(condition)
                && condition.descendants().all(|d| d.kind() != tx0_sql::kind::SUBQUERY)
            {
                super::report(cx, having, "this condition uses no aggregate; filter in `WHERE`").emit();
            }
        }
    }
}
