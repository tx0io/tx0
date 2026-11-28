use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::calls_named;
use crate::types::declared_type;

/// `Thread.Abort` raises an exception at an arbitrary point of the target thread, possibly in
/// the middle of updating shared state or holding a lock; `Suspend` stops it while it may
/// hold a lock. Modern .NET throws `PlatformNotSupportedException` for them. Cooperative
/// cancellation with a `CancellationToken` stops a thread at points it chooses.
pub(crate) struct ThreadAbort(RuleInfo);

impl ThreadAbort {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-abort",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a thread is aborted, suspended or resumed, which can corrupt state or deadlock",
        ))
    }
}

impl Default for ThreadAbort {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadAbort {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Abort", "Suspend", "Resume"]) {
            let Some(receiver) = call.receiver else { continue };
            let thread = declared_type(receiver)
                .is_some_and(|t| t == "Thread" || t == "System.Threading.Thread")
                || receiver.text().ends_with(b"Thread.CurrentThread")
                || receiver.text() == b"Thread.CurrentThread";
            if thread && call.arg_count() == 0 {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`Thread.{name}` can stop a thread in the middle of its work"))
                    .note("cancel cooperatively with a `CancellationToken`")
                    .emit();
            }
        }
    }
}
