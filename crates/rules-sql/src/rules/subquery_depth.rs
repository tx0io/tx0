use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::SUBQUERY;

use super::info_with;

/// Subqueries nested inside subqueries are hard to read; common table expressions name the
/// steps. The maximum depth is the parameter `max`, 4 by default.
pub(crate) struct SubqueryDepth(RuleInfo);

impl SubqueryDepth {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "subquery-depth",
            Tier::Strict,
            &["maintainability"],
            "subqueries are nested deeper than the configured maximum",
            &[("max", 4, "the deepest nesting of subqueries allowed")],
        ))
    }
}

impl Default for SubqueryDepth {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SubqueryDepth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for sub in cx.nodes_of(SUBQUERY) {
            let depth = 1 + sub.ancestors().filter(|a| a.kind() == SUBQUERY).count();
            if i64::try_from(depth).unwrap_or(i64::MAX) == max + 1 {
                super::report(cx, sub, format!("subqueries are nested more than {max} deep here")).emit();
            }
        }
    }
}
