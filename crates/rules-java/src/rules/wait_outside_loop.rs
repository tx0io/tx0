use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_CALL;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, in_loop};

/// `lock.wait()` can return without a `notify`, a spurious wakeup, and another thread may
/// have changed the condition again between the `notify` and the moment this thread runs.
/// Code that waits checks its condition in a loop: `while (!ready) lock.wait();`.
///
/// Reported are calls of `wait` with up to two arguments that are not inside a loop in the
/// same method or lambda.
pub(crate) struct WaitOutsideLoop(RuleInfo);

impl WaitOutsideLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "wait-outside-loop",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "`wait()` is called without a loop that checks the condition again",
        ))
    }
}

impl Default for WaitOutsideLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WaitOutsideLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            if !call.named("wait") || call.arg_count() > 2 || in_loop(expr) {
                continue;
            }
            cx.report(expr, "`wait()` is not in a loop that checks the condition again")
                .note("it may return spuriously or after the condition changed back")
                .emit();
        }
    }
}
