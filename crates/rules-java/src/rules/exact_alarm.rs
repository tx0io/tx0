use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use super::test_code::imports_from;

/// Exact alarms wake the device when they fire, wherever that falls between the windows the
/// system groups wake-ups into, and need a special permission on recent versions. Most
/// timers can use `set` or `setWindow`.
///
/// Reported, in files that import `android`, is `setExact`, `setExactAndAllowWhileIdle`
/// and `setAlarmClock`.
pub(crate) struct ExactAlarm(RuleInfo);

impl ExactAlarm {
    pub(crate) fn new() -> Self {
        Self(info(
            "precise-alarm-wakeup",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "an Android alarm is set to fire at an exact time, which wakes the device outside the batches the system plans",
        ))
    }
}

impl Default for ExactAlarm {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExactAlarm {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "android.") {
            return;
        }
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["setExact", "setExactAndAllowWhileIdle", "setAlarmClock"]) {
            if call.receiver.is_some() {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this alarm wakes the device at an exact time").emit();
        }
    }
}
