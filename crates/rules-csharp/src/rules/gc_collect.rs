use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::calls_named;

/// The garbage collector tunes itself to the program's allocations; a forced collection
/// interrupts all threads and promotes live objects, which usually makes later collections
/// slower. Code that needs it, such as benchmarks and memory tests, says so in a suppression.
pub(crate) struct GcCollect(RuleInfo);

impl GcCollect {
    pub(crate) fn new() -> Self {
        Self(info(
            "gc-collect",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`GC.Collect` is called explicitly",
        ))
    }
}

impl Default for GcCollect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GcCollect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Collect"]) {
            if call.receiver_is(&["GC", "System.GC"]) {
                cx.report(call.node, "a garbage collection is forced here").emit();
            }
        }
    }
}
