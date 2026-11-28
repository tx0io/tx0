use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// The coroutines test library deprecated `runBlockingTest`, `TestCoroutineDispatcher` and
/// `TestCoroutineScope` in favour of `runTest`, `StandardTestDispatcher` and `TestScope`,
/// which handle virtual time and uncaught exceptions consistently.
pub(crate) struct DeprecatedCoroutineTest(RuleInfo);

impl DeprecatedCoroutineTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "deprecated-coroutine-test-api",
            Tier::Recommended,
            Level::Warning,
            &["smell", "test"],
            "a test uses `runBlockingTest`, `TestCoroutineDispatcher` or `TestCoroutineScope`, which the test library replaced",
        ))
    }
}

impl Default for DeprecatedCoroutineTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecatedCoroutineTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let replacement = match call.name() {
                Some("runBlockingTest") => "runTest",
                Some("TestCoroutineDispatcher") => "StandardTestDispatcher",
                Some("TestCoroutineScope") => "TestScope",
                _ => continue,
            };
            if call.callee.kind() != NAME_REF {
                continue;
            }
            let name = text(call.callee).to_owned();
            cx.report(call.callee, format!("`{name}` is deprecated in favour of `{replacement}`")).emit();
        }
    }
}
