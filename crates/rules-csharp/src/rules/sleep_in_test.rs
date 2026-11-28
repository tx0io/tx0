use crate::syntax::{calls_named, enclosing_body, is_test_method};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A fixed wait is either too short on a busy build machine, and the test fails at random,
/// or longer than needed everywhere else. Waiting for the event itself, with a timeout, or a
/// fake clock, keeps tests fast and stable.
pub(crate) struct SleepInTest(RuleInfo);

impl SleepInTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "sleep-in-test",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a test waits with `Thread.Sleep` or `Task.Delay`, which makes it slow and flaky",
        ))
    }
}

impl Default for SleepInTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SleepInTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Sleep", "Delay"]) {
            let fixed_wait = (call.named("Sleep") && call.receiver_is(&["Thread"]))
                || (call.named("Delay") && call.receiver_is(&["Task"]));
            if !fixed_wait || !enclosing_body(call.node).is_some_and(is_test_method) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(call.node, format!("the test waits a fixed time with `{name}`")).emit();
        }
    }
}
