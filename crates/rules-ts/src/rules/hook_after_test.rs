use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, CALL_EXPR, EXPR_STMT};

use super::{info, testing};

/// Hooks such as `beforeEach` apply to every test of their suite, wherever they are
/// written. One written after the tests reads as if it applied only to the tests below it,
/// so hooks belong at the start of the suite.
///
/// Reported are hook calls that follow a test or nested suite in the same suite body.
pub(crate) struct HookAfterTest(RuleInfo);

impl HookAfterTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "hook-after-test",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a setup or teardown hook comes after tests in its suite",
        ))
    }
}

impl Default for HookAfterTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HookAfterTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            if found.role != testing::Role::Suite {
                continue;
            }
            let Some(body) = found.callback().and_then(|f| f.child(BLOCK)) else { continue };
            let mut after_test = false;
            for statement in body.children().filter(|s| s.kind() == EXPR_STMT) {
                let Some(inner) =
                    statement.first_child().filter(|c| c.kind() == CALL_EXPR).and_then(testing::test_call)
                else {
                    continue;
                };
                match inner.role {
                    testing::Role::Hook if after_test => {
                        cx.report(
                            crate::syntax::callee(inner.call).unwrap_or(inner.call),
                            format!("`{}` comes after tests it also applies to", inner.base),
                        )
                        .emit();
                    }
                    testing::Role::Hook => {}
                    _ => after_test = true,
                }
            }
        }
    }
}
