use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `runBlocking` in a `suspend` function, or in a lambda that a coroutine builder runs, blocks
/// the thread of the coroutine until the inner work is done. On a dispatcher with few threads
/// this starves other coroutines and can deadlock when the inner work needs the same thread.
/// The coroutines documentation says not to use it from a coroutine.
///
/// The code counts as running in a coroutine in the body of a `suspend` function, and in a
/// lambda passed to a builder such as `launch`, `async`, `withContext` or `runBlocking` itself,
/// also through lambdas that run in place, such as those of `let` or `forEach`. Files that do
/// not import from `kotlinx.coroutines` are left alone.
pub(crate) struct BlockingInCoroutine(RuleInfo);

impl BlockingInCoroutine {
    pub(crate) fn new() -> Self {
        Self(info(
            "run-blocking-in-coroutine",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "`runBlocking` is called in a coroutine and blocks the thread it runs on",
        ))
    }
}

impl Default for BlockingInCoroutine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BlockingInCoroutine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !Imports::of(cx).uses_package("kotlinx.coroutines") {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF
                || call.name() != Some("runBlocking")
                || !in_coroutine(node, true)
            {
                continue;
            }
            cx.report(
                call.callee,
                "`runBlocking` inside a coroutine blocks its thread until the inner work ends",
            )
            .note("call the suspending code directly, or switch context with `withContext`")
            .emit();
        }
    }
}
