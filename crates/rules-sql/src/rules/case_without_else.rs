use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CASE_EXPR, ELSE_CLAUSE};

use super::info;

/// A `CASE` expression without `ELSE` gives NULL when no branch matches. Writing `ELSE`
/// says what happens then, even if it is NULL.
pub(crate) struct CaseWithoutElse(RuleInfo);

impl CaseWithoutElse {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-without-else",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `CASE` expression has no `ELSE`, so unmatched values give NULL",
        ))
    }
}

impl Default for CaseWithoutElse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseWithoutElse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for case in cx.nodes_of(CASE_EXPR) {
            if case.child(ELSE_CLAUSE).is_none() {
                let Some(keyword) = case.first_token() else { continue };
                let _ = keyword;
                super::report(cx, case, "this `CASE` has no `ELSE` and gives NULL when nothing matches")
                    .emit();
            }
        }
    }
}
