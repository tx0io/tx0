use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::test_code::test_methods;
use crate::syntax::Call;

/// A fixed sleep waits too long on a fast machine and too short on a loaded one, so the
/// test is slow and flaky at once. Waiting for the condition itself, with a latch, a future
/// or a polling helper, is both faster and reliable.
///
/// Reported is `Thread.sleep` or `sleep` of a `TimeUnit` constant inside a test method.
pub(crate) struct SleepInTest(RuleInfo);

impl SleepInTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "fixed-wait-in-test",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a test waits with `Thread.sleep`, which makes it slow and still fails when the machine is slower than expected",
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
        let mut found = Vec::new();
        for method in test_methods(cx) {
            for call_node in method.descendants().filter(|d| d.kind() == tx0_java::kind::METHOD_CALL) {
                let Some(call) = Call::of(call_node) else { continue };
                let sleeps = call.named("sleep")
                    && call
                        .receiver
                        .is_some_and(|r| r.text() == b"Thread" || r.text().starts_with(b"TimeUnit."));
                if sleeps {
                    found.push(call_node);
                }
            }
        }
        for node in found {
            cx.report(node, "this test waits a fixed time instead of for a condition").emit();
        }
    }
}
