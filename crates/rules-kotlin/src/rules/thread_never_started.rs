use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `Thread { work() }` on its own line creates a thread object and drops it: the work never
/// runs. `thread { work() }` from the standard library, or `.start()`, runs it.
pub(crate) struct ThreadNeverStarted(RuleInfo);

impl ThreadNeverStarted {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-never-started",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a `Thread` is created as a statement and never started",
        ))
    }
}

impl Default for ThreadNeverStarted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadNeverStarted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF || call.name() != Some("Thread") || !call.is_statement() {
                continue;
            }
            cx.report(node, "the thread is created and dropped without being started")
                .note("call `start()` on it, or use `thread { ... }`")
                .emit();
        }
    }
}
