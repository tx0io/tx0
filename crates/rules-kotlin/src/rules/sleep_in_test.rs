use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A fixed sleep in a test is too long on a fast machine and too short on a slow one. A
/// latch, a polling helper with a timeout, or virtual time in coroutine tests waits for the
/// actual condition.
pub(crate) struct SleepInTest(RuleInfo);

impl SleepInTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-waits-with-sleep",
            Tier::Strict,
            Level::Warning,
            &["test"],
            "a test waits with `Thread.sleep`, which makes it slow and flaky",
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
        for decl in cx.nodes_of(FUN_DECL) {
            if !annotations(decl).contains(&"Test") {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            for node in body.descendants() {
                let Some(call) = Call::of(node) else { continue };
                if call.name() == Some("sleep") && call.receiver().is_some_and(|r| names(r, "Thread")) {
                    cx.report(node, "the test sleeps for a fixed time")
                        .note("wait for the condition instead")
                        .emit();
                }
            }
        }
    }
}
