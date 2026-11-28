use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CATCH_BLOCK, STMT_LIST};

use super::info;
use crate::syntax::statements;

/// `BEGIN CATCH END CATCH` with nothing inside: every error of the `TRY` block is
/// discarded and the batch goes on as if it had succeeded.
pub(crate) struct EmptyCatchBlock(RuleInfo);

impl EmptyCatchBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-catch-block",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `CATCH` block is empty, so errors are silently discarded",
        ))
    }
}

impl Default for EmptyCatchBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyCatchBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for catch in cx.nodes_of(CATCH_BLOCK) {
            let empty = catch.child(STMT_LIST).is_none_or(|l| statements(l).next().is_none());
            if empty {
                super::report(cx, catch, "this `CATCH` block discards every error").emit();
            }
        }
    }
}
