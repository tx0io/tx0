use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `runCatching` catches every `Throwable`, `CancellationException` included. In a coroutine
/// that means a cancelled job keeps running after the block, with the cancellation stored as
/// an ordinary failure. Catching the expected exceptions, or rethrowing cancellation, keeps
/// cancellation working.
pub(crate) struct RunCatchingInCoroutine(RuleInfo);

impl RunCatchingInCoroutine {
    pub(crate) fn new() -> Self {
        Self(info(
            "run-catching-in-coroutine",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "`runCatching` wraps code in a coroutine and turns its cancellation into a failed result",
        ))
    }
}

impl Default for RunCatchingInCoroutine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RunCatchingInCoroutine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("runCatching") || call.lambdas().len() != 1 || !in_coroutine(node, true) {
                continue;
            }
            cx.report(call.callee, "`runCatching` in a coroutine also catches its cancellation")
                .note("catch the exceptions you expect, or rethrow `CancellationException`")
                .emit();
        }
    }
}
