use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `async { work() }` as a statement computes a value nobody reads. `launch` says that no
/// result is wanted; with `async`, a failure stays in the dropped `Deferred` until the scope
/// fails, which reads like a bug in either case.
pub(crate) struct DroppedDeferred(RuleInfo);

impl DroppedDeferred {
    pub(crate) fn new() -> Self {
        Self(info(
            "dropped-async-result",
            Tier::Recommended,
            Level::Warning,
            &["smell", "concurrency"],
            "the `Deferred` of `async` is dropped, so its result is never awaited",
        ))
    }
}

impl Default for DroppedDeferred {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DroppedDeferred {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !Imports::of(cx).uses_package("kotlinx.coroutines") {
            return;
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("async") || call.lambdas().is_empty() || !call.is_statement() {
                continue;
            }
            cx.report(call.callee, "the result of `async` is dropped")
                .note("use `launch` when no result is needed, or keep the `Deferred` and await it")
                .emit();
        }
    }
}
