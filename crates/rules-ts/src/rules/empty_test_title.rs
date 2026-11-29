use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};
use crate::syntax::string_constant;

/// A test with an empty title shows up in reports as nothing, and its failure cannot be
/// traced back to it without reading the stack.
///
/// Reported are tests and suites whose literal title is empty or whitespace.
pub(crate) struct EmptyTestTitle(RuleInfo);

impl EmptyTestTitle {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-test-title",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a test or suite has an empty title",
        ))
    }
}

impl Default for EmptyTestTitle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyTestTitle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::test_calls(cx) {
            let Some(title) = found.title() else { continue };
            if string_constant(title).is_some_and(|t| t.trim().is_empty()) {
                cx.report(title, "this title is empty").emit();
            }
        }
    }
}
