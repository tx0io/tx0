use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};

/// The body of a `describe` runs while tests are collected, before any of them. An
/// assertion there is not part of a test: its failure aborts collection or is reported
/// against no test, and it checks state that the hooks have not set up yet.
///
/// Reported are `expect(...)` calls whose nearest enclosing function is the callback of a
/// suite.
pub(crate) struct AssertionOutsideTest(RuleInfo);

impl AssertionOutsideTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertion-outside-test",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assertion runs in the body of a suite or at the top of a test file, outside any test",
        ))
    }
}

impl Default for AssertionOutsideTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertionOutsideTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            let Some(function) = super::react::enclosing_function(found.start) else { continue };
            let Some((owner, callback)) = testing::owner(found.start) else { continue };
            if callback == function && owner.role == testing::Role::Suite {
                cx.report(found.start, "this assertion runs while tests are collected, outside any test")
                    .emit();
            }
        }
    }
}
