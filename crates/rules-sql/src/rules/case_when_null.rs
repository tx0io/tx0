use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CASE_EXPR, WHEN_CLAUSE};

use super::info;
use crate::syntax::is_null;

/// `CASE x WHEN NULL THEN ...` compares `x = NULL`, which is never true, so the branch is
/// never taken. `CASE WHEN x IS NULL THEN ...` tests for NULL. Reported is the `NULL` of each
/// such branch of a simple `CASE`.
pub(crate) struct CaseWhenNull(RuleInfo);

impl CaseWhenNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-when-null",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a simple `CASE` has a `WHEN NULL` branch, which is never taken",
        ))
    }
}

impl Default for CaseWhenNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseWhenNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for case in cx.nodes_of(CASE_EXPR) {
            if case.children().next().is_none_or(|c| c.kind() == WHEN_CLAUSE) {
                continue;
            }
            for when in case.children().filter(|c| c.kind() == WHEN_CLAUSE) {
                if let Some(value) = when.first_child().filter(|v| is_null(*v)) {
                    super::report(
                        cx,
                        value,
                        "`WHEN NULL` compares with `=` and is never taken; use `WHEN x IS NULL`",
                    )
                    .emit();
                }
            }
        }
    }
}
