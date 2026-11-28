use crate::syntax::{calls_named, in_async};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Task.WaitAll` holds the calling thread until every task is done, which defeats the
/// purpose of an `async` method and can deadlock under a synchronization context.
/// `await Task.WhenAll(...)` waits without blocking.
pub(crate) struct BlockingWaitAllInAsync(RuleInfo);

impl BlockingWaitAllInAsync {
    pub(crate) fn new() -> Self {
        Self(info(
            "blocking-wait-all-in-async",
            Tier::Recommended,
            Level::Warning,
            &["bug", "performance"],
            "an `async` method waits with `Task.WaitAll` or `Task.WaitAny`, which block the thread where `WhenAll` and `WhenAny` would await",
        ))
    }
}

impl Default for BlockingWaitAllInAsync {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BlockingWaitAllInAsync {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["WaitAll", "WaitAny"]) {
            if call.receiver_is(&["Task", "System.Threading.Tasks.Task"]) && in_async(call.node) {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                let better = if call.named("WaitAll") { "WhenAll" } else { "WhenAny" };
                cx.report(call.node, format!("`Task.{name}` blocks inside an `async` method"))
                    .note(format!("await `Task.{better}`"))
                    .emit();
            }
        }
    }
}
