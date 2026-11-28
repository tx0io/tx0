use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{calls_named, holds_monitor};
use crate::types::names_class;

/// `Thread.sleep` inside `synchronized` code keeps the monitor for the whole pause: every
/// other thread that needs it waits too, for nothing. `lock.wait(timeout)` gives the
/// monitor up while waiting, and sleeping outside the block holds nothing.
pub(crate) struct SleepWhileLocked(RuleInfo);

impl SleepWhileLocked {
    pub(crate) fn new() -> Self {
        Self(info(
            "sleep-while-locked",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "performance"],
            "`Thread.sleep` is called while a monitor is held",
        ))
    }
}

impl Default for SleepWhileLocked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SleepWhileLocked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["sleep"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["sleep"]) {
            if !call.named("sleep")
                || !call.receiver.is_some_and(|r| names_class(&scopes, r, "java.lang.Thread"))
            {
                continue;
            }
            if !holds_monitor(expr) {
                continue;
            }
            cx.report(expr, "the thread sleeps while it holds a monitor")
                .note("other threads that need the monitor wait for the whole pause; `wait(timeout)` releases it")
                .emit();
        }
    }
}
