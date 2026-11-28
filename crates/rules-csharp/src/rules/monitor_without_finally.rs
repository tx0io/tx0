use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::FINALLY_CLAUSE;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls_named, enclosing_body};

/// When the code between `Monitor.Enter` and `Monitor.Exit` throws, the monitor stays held and
/// every other thread that wants it waits forever. `lock`, or `Exit` in a `finally` block,
/// releases it on every path.
pub(crate) struct MonitorWithoutFinally(RuleInfo);

impl MonitorWithoutFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "monitor-without-finally",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`Monitor.Enter` is called outside a `try` whose `finally` calls `Monitor.Exit`",
        ))
    }
}

impl Default for MonitorWithoutFinally {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MonitorWithoutFinally {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Enter", "TryEnter"]) {
            if !call.receiver_is(&["Monitor", "System.Threading.Monitor"]) {
                continue;
            }
            let Some(function) = enclosing_body(call.node) else { continue };
            let released = function.descendants().filter(|n| n.kind() == FINALLY_CLAUSE).any(|f| {
                f.descendants()
                    .filter_map(Call::of)
                    .any(|c| c.named("Exit") && c.receiver_is(&["Monitor", "System.Threading.Monitor"]))
            });
            if !released {
                cx.report(call.node, "this monitor is not released in a `finally` block")
                    .note("use `lock`, or call `Monitor.Exit` in `finally`")
                    .emit();
            }
        }
    }
}
