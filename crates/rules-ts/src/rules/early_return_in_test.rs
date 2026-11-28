use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, RETURN_STMT};

use super::{info, testing};

/// A test that returns before its assertions, often behind a condition such as a missing
/// environment variable, is reported as passed. Skipping it explicitly, with `it.skip` or
/// the framework's skip function, shows that it did not run.
///
/// Reported are `return` statements without a value in the body of a test, outside nested
/// functions.
pub(crate) struct EarlyReturnInTest(RuleInfo);

impl EarlyReturnInTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "early-return-in-test",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a test returns early without a value, so it passes without checking anything",
        ))
    }
}

impl Default for EarlyReturnInTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EarlyReturnInTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            if found.role != testing::Role::Test {
                continue;
            }
            let Some(body) = found.callback().and_then(|f| f.child(BLOCK)) else { continue };
            for node in crate::syntax::own_descendants(body) {
                if node.kind() == RETURN_STMT && node.first_child().is_none() {
                    cx.report(node, "this test returns early and passes without its assertions").emit();
                }
            }
        }
    }
}
