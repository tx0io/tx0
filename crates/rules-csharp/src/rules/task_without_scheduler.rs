use crate::syntax::calls_named;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Without an explicit `TaskScheduler`, `ContinueWith` and `Task.Factory.StartNew` use
/// `TaskScheduler.Current`, the scheduler of the task that happens to be running. Called from
/// a UI continuation, work meant for the thread pool then runs on the UI thread. Passing
/// `TaskScheduler.Default`, or using `Task.Run` and `await`, makes the choice explicit.
pub(crate) struct TaskWithoutScheduler(RuleInfo);

impl TaskWithoutScheduler {
    pub(crate) fn new() -> Self {
        Self(info(
            "task-without-scheduler",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`ContinueWith` or `TaskFactory.StartNew` runs on whatever scheduler is current, as no scheduler is passed",
        ))
    }
}

impl Default for TaskWithoutScheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TaskWithoutScheduler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["ContinueWith", "StartNew"]) {
            let Some(receiver) = call.receiver else { continue };
            if call.named("StartNew") && !receiver.text().ends_with(b"Factory") {
                continue;
            }
            if call.args.text().windows(8).any(|w| w.eq_ignore_ascii_case(b"schedule"))
                || (call.named("StartNew") && call.arg_count() >= 4)
            {
                continue;
            }
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(
                call.node,
                format!("`{name}` runs on the current scheduler, which depends on the caller"),
            )
            .note("pass `TaskScheduler.Default` or another scheduler")
            .emit();
        }
    }
}
