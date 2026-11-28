use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `@Synchronized` takes the object's monitor while the function body runs on a thread. A
/// `suspend` function gives up its thread at each suspension point, and the code after it
/// may run on another thread, so the monitor no longer guards the function as a whole. The
/// coroutines guide uses `Mutex.withLock` for mutual exclusion in suspending code.
pub(crate) struct SynchronizedSuspend(RuleInfo);

impl SynchronizedSuspend {
    pub(crate) fn new() -> Self {
        Self(info(
            "synchronized-suspend-function",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a `suspend` function is marked `@Synchronized`, whose lock is released at every suspension",
        ))
    }
}

impl Default for SynchronizedSuspend {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SynchronizedSuspend {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !has_modifier(decl, SUSPEND_KW) || !annotations(decl).contains(&"Synchronized") {
                continue;
            }
            let at = decl.child(NAME).unwrap_or(decl);
            cx.report(
                at,
                "`@Synchronized` does not hold its lock across the suspensions of a `suspend` function",
            )
            .note("use a `Mutex` with `withLock`")
            .emit();
        }
    }
}
