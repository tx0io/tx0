use crate::syntax::{calls_named, in_async};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Blocking on a task holds a thread for the whole wait and, where a synchronization context
/// is present, as in UI code and classic ASP.NET, can deadlock when the task needs that
/// context to finish. Inside `async` methods another rule reports this; here the call is in
/// synchronous code, where it is sometimes the only option, so the rule is strict.
pub(crate) struct SyncOverAsync(RuleInfo);

impl SyncOverAsync {
    pub(crate) fn new() -> Self {
        Self(info(
            "sync-over-async",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a task is waited for synchronously with `Wait()`, `.Result` or `GetAwaiter().GetResult()`",
        ))
    }
}

impl Default for SyncOverAsync {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SyncOverAsync {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["GetResult", "Wait"]) {
            if in_async(call.node) {
                continue;
            }
            let message = if call.named("GetResult") {
                let Some(receiver) = call.receiver else { continue };
                if !receiver.text().ends_with(b"GetAwaiter()") {
                    continue;
                }
                "`GetAwaiter().GetResult()` blocks this thread until the task ends"
            } else {
                let Some(receiver) = call.receiver else { continue };
                if call.arg_count() != 0
                    || receiver.text().ends_with(b"Monitor")
                    || receiver.text().ends_with(b"Semaphore")
                {
                    continue;
                }
                let text = receiver.text();
                let task_like = text.ends_with(b"Task") || text.ends_with(b"task") || text.ends_with(b")");
                if !task_like {
                    continue;
                }
                "`Wait()` blocks this thread until the task ends"
            };
            cx.report(call.node, message).emit();
        }
    }
}
