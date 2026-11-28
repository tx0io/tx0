use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `async { work() }.await()` starts a coroutine and waits for it on the spot. Nothing runs
/// alongside it, so it only adds a coroutine; `withContext` switches the context when that
/// is what the `async` was for, and otherwise the work can be called directly.
pub(crate) struct AsyncAwaitAtOnce(RuleInfo);

impl AsyncAwaitAtOnce {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-awaited-at-once",
            Tier::Recommended,
            Level::Warning,
            &["smell", "concurrency"],
            "`async { }` is awaited right away, so nothing runs concurrently with it",
        ))
    }
}

impl Default for AsyncAwaitAtOnce {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncAwaitAtOnce {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("await") || call.arg_count() != 0 {
                continue;
            }
            let Some(started) = call.receiver().map(unparen).and_then(Call::of) else { continue };
            if started.name() != Some("async") || started.lambdas().len() != 1 {
                continue;
            }
            cx.report(node, "the `async` coroutine is awaited at once, so it runs alone")
                .note("call the work directly, or use `withContext` to switch the dispatcher")
                .emit();
        }
    }
}
