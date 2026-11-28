use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};

/// `it.only`, `describe.only`, `fit` and `fdescribe` run only the marked tests and skip
/// every other test of the file, or of the whole run. Committed by accident, they make the
/// suite pass while most of it never runs.
///
/// Reported are such calls of Jest, Vitest, Mocha and Jasmine.
pub(crate) struct FocusedTest(RuleInfo);

impl FocusedTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "focused-test",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a test or suite is marked with `.only`, so the other tests of the file do not run",
        ))
    }
}

impl Default for FocusedTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FocusedTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            if found.has("only") || found.base == "fit" || found.base == "fdescribe" {
                cx.report(
                    crate::syntax::callee(found.call).unwrap_or(found.call),
                    "only this test or suite runs, and the others are skipped",
                )
                .emit();
            }
        }
    }
}
