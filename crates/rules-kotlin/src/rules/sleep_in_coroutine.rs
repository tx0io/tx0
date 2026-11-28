use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `Thread.sleep(100)` or `TimeUnit.SECONDS.sleep(1)` in a coroutine blocks the thread the
/// coroutine runs on, so no other coroutine can use it meanwhile, and the coroutine cannot be
/// cancelled while it sleeps. `delay` suspends instead.
///
/// The code counts as running in a coroutine as for `run-blocking-in-coroutine`, except in the
/// lambda of `runBlocking`, whose thread waits anyway.
pub(crate) struct SleepInCoroutine(RuleInfo);

impl SleepInCoroutine {
    pub(crate) fn new() -> Self {
        Self(info(
            "sleep-in-coroutine",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency", "performance"],
            "`Thread.sleep` blocks the thread of a coroutine instead of suspending it",
        ))
    }
}

impl Default for SleepInCoroutine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SleepInCoroutine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !Imports::of(cx).uses_package("kotlinx.coroutines") {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("sleep") {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let time_unit =
                receiver.kind() == DOT_EXPR && receiver.first_child().is_some_and(|r| names(r, "TimeUnit"));
            if !(names(receiver, "Thread") || time_unit) || !in_coroutine(node, false) {
                continue;
            }
            cx.report(call.callee, format!("`{}` blocks the thread of the coroutine", one_line(call.callee)))
                .note("`delay` suspends the coroutine without holding the thread")
                .emit();
        }
    }
}
