use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};

/// A skipped test, as `it.skip` or `xit`, is reported as neither passed nor failed and is
/// easily forgotten. Tests that cannot run yet are better tracked with a reason in their
/// title, or removed.
///
/// Reported are `.skip` calls and the `x` forms of Jest, Vitest, Mocha and Jasmine.
pub(crate) struct SkippedTest(RuleInfo);

impl SkippedTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "skipped-test",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a test or suite is skipped, so it passes without running",
        ))
    }
}

impl Default for SkippedTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SkippedTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            if found.has("skip") || found.base.starts_with('x') {
                cx.report(
                    crate::syntax::callee(found.call).unwrap_or(found.call),
                    "this test is skipped and does not run",
                )
                .emit();
            }
        }
    }
}
