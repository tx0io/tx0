use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Catching `InterruptedException` clears the interrupt flag of the thread. Code higher up
/// that checks the flag to stop no longer sees the request. The usual handling is to throw
/// again or to call `Thread.currentThread().interrupt()`.
pub(crate) struct InterruptStatusLost(RuleInfo);

impl InterruptStatusLost {
    pub(crate) fn new() -> Self {
        Self(info(
            "interrupt-status-lost",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "an `InterruptedException` is caught and neither rethrown nor the thread's interrupt flag restored",
        ))
    }
}

impl Default for InterruptStatusLost {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InterruptStatusLost {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(param) = clause.child(PARAM) else { continue };
            if declared_type(param).and_then(type_name) != Some("InterruptedException") {
                continue;
            }
            let Some(body) = clause.child(BLOCK) else { continue };
            let handled = body.descendants().any(|n| {
                n.kind() == THROW_EXPR || Call::of(n).is_some_and(|c| c.name() == Some("interrupt"))
            });
            if handled {
                continue;
            }
            cx.report(param, "the interrupt request is dropped: the flag is cleared and not set again")
                .note("call `Thread.currentThread().interrupt()` or throw again")
                .emit();
        }
    }
}
