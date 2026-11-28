use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::CASE_EXPR;

use super::info_with;

/// `CASE` expressions nested in `CASE` expressions are hard to read. The maximum depth is
/// the parameter `max`, 3 by default.
pub(crate) struct NestedCase(RuleInfo);

impl NestedCase {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "nested-case",
            Tier::Strict,
            &["maintainability"],
            "`CASE` expressions are nested deeper than the configured maximum",
            &[("max", 3, "the deepest nesting of CASE expressions allowed")],
        ))
    }
}

impl Default for NestedCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for case in cx.nodes_of(CASE_EXPR) {
            let depth = 1 + case.ancestors().filter(|a| a.kind() == CASE_EXPR).count();
            if i64::try_from(depth).unwrap_or(i64::MAX) == max + 1 {
                super::report(cx, case, format!("`CASE` expressions are nested more than {max} deep here"))
                    .emit();
            }
        }
    }
}
