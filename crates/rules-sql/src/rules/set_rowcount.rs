use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::SET_STMT;

use super::info;
use crate::syntax::dialect;

/// `SET ROWCOUNT n` limits every following statement of the session, including inserts,
/// updates and deletes in triggers and called procedures, and is deprecated for those.
/// `TOP (n)` limits the one statement meant.
pub(crate) struct SetRowcount(RuleInfo);

impl SetRowcount {
    pub(crate) fn new() -> Self {
        Self(info(
            "set-rowcount",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`SET ROWCOUNT` limits the rows of every following statement",
        ))
    }
}

impl Default for SetRowcount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SetRowcount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for set in cx.nodes_of(SET_STMT) {
            let tokens: Vec<_> = set.child_tokens().collect();
            if tokens.get(1).is_some_and(|t| t.text().eq_ignore_ascii_case(b"rowcount"))
                && tokens.get(2).is_none_or(|t| t.text() != b"0")
            {
                super::report(cx, set, "`SET ROWCOUNT` affects every following statement; use `TOP`").emit();
            }
        }
    }
}
