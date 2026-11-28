use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `newSingleThreadContext` and `newFixedThreadPoolContext` create threads that live until
/// the dispatcher is closed. The coroutines library marks them as delicate: a dispatcher
/// that is created repeatedly or never closed leaks threads. `Dispatchers.Default` or
/// `Dispatchers.IO.limitedParallelism(n)` share threads instead.
pub(crate) struct DedicatedThreadContext(RuleInfo);

impl DedicatedThreadContext {
    pub(crate) fn new() -> Self {
        Self(info(
            "dedicated-thread-context",
            Tier::Strict,
            Level::Warning,
            &["concurrency", "performance"],
            "a coroutine dispatcher with threads of its own is created, which has to be closed",
        ))
    }
}

impl Default for DedicatedThreadContext {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DedicatedThreadContext {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(name, "newSingleThreadContext" | "newFixedThreadPoolContext")
                || call.callee.kind() != NAME_REF
            {
                continue;
            }
            cx.report(
                call.callee,
                format!("`{name}` creates threads that stay until the dispatcher is closed"),
            )
            .note("share threads with `limitedParallelism`, or close the dispatcher")
            .emit();
        }
    }
}
