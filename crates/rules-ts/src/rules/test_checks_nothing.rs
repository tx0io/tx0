use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, PARAM, PARAM_LIST, THROW_STMT};

use super::{info, testing};

/// A test without an assertion only checks that the code under test does not throw.
/// That is sometimes the intent, but more often the assertion was forgotten or lives in a
/// callback that never runs.
///
/// Reported are tests whose body calls and constructs nothing, awaits nothing and throws
/// nothing, unless the callback takes parameters, which may be a test context or `done`.
pub(crate) struct TestChecksNothing(RuleInfo);

impl TestChecksNothing {
    pub(crate) fn new() -> Self {
        Self(info(
            "test-checks-nothing",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a test runs no code at all, so it passes without checking anything",
        ))
    }
}

impl Default for TestChecksNothing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TestChecksNothing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            if found.role != testing::Role::Test
                || found.has("todo")
                || found.has("skip")
                || found.base.starts_with('x')
            {
                continue;
            }
            let Some(callback) = found.callback() else { continue };
            if callback.child(PARAM_LIST).is_some_and(|l| l.children().any(|p| p.kind() == PARAM)) {
                continue;
            }
            if callback.kind() == tx0_ts::kind::ARROW_FUNCTION && callback.child(PARAM_LIST).is_none() {
                continue;
            }
            let acts = callback.descendants().any(|n| {
                [
                    THROW_STMT,
                    CALL_EXPR,
                    tx0_ts::kind::NEW_EXPR,
                    tx0_ts::kind::AWAIT_EXPR,
                    tx0_ts::kind::TAGGED_TEMPLATE_EXPR,
                ]
                .contains(&n.kind())
            });
            if !acts {
                cx.report(
                    found.title().unwrap_or(found.call),
                    "this test calls nothing, so it checks nothing",
                )
                .emit();
            }
        }
    }
}
