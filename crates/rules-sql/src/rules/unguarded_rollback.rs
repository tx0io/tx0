use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CATCH_BLOCK, IF_STMT, ROLLBACK_STMT};

use super::info;
use crate::syntax::dialect;

/// `ROLLBACK` in a `CATCH` block fails with "no corresponding BEGIN TRANSACTION" when the
/// error happened before the transaction began or after it ended, and that second error
/// replaces the first. `IF @@TRANCOUNT > 0 ROLLBACK` or `XACT_STATE()` guards it.
pub(crate) struct UnguardedRollback(RuleInfo);

impl UnguardedRollback {
    pub(crate) fn new() -> Self {
        Self(info(
            "unguarded-rollback",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `CATCH` block rolls back without checking that a transaction is open",
        ))
    }
}

impl Default for UnguardedRollback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnguardedRollback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for rollback in cx.nodes_of(ROLLBACK_STMT) {
            let Some(catch) = rollback.ancestors().find(|a| a.kind() == CATCH_BLOCK) else { continue };
            let guarded = rollback.ancestors().take_while(|a| *a != catch).any(|a| {
                a.kind() == IF_STMT && {
                    let text = cx.text_of(a.first_child().unwrap_or(a)).to_ascii_lowercase();
                    text.contains("@@trancount") || text.contains("xact_state")
                }
            });
            if !guarded && !cx.text_of(rollback).to_ascii_lowercase().contains("to ") {
                super::report(
                    cx,
                    rollback,
                    "this fails when no transaction is open; check `@@TRANCOUNT` first",
                )
                .emit();
            }
        }
    }
}
