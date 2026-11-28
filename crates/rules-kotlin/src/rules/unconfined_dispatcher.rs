use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A coroutine on `Dispatchers.Unconfined` runs on the caller's thread until its first
/// suspension and then on the thread that resumes it. The coroutines guide reserves it for
/// special cases; in ordinary code it makes the thread of each line hard to predict.
pub(crate) struct UnconfinedDispatcher(RuleInfo);

impl UnconfinedDispatcher {
    pub(crate) fn new() -> Self {
        Self(info(
            "unconfined-dispatcher",
            Tier::Strict,
            Level::Warning,
            &["concurrency"],
            "`Dispatchers.Unconfined` runs a coroutine on whatever thread resumes it",
        ))
    }
}

impl Default for UnconfinedDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnconfinedDispatcher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(DOT_EXPR) {
            if node.last_token().is_none_or(|t| token_text(t) != "Unconfined")
                || !names(node, "Dispatchers.Unconfined")
            {
                continue;
            }
            cx.report(
                node,
                "`Dispatchers.Unconfined` leaves the thread of the coroutine to whoever resumes it",
            )
            .emit();
        }
    }
}
