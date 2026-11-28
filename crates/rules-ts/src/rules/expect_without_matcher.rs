use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};

/// `expect(value)` only starts an assertion; nothing is checked until a matcher such as
/// `toBe` is called. In Chai, words such as `to`, `be` and `have` are only connectors. A
/// statement that ends there passes always.
///
/// Reported are statements that consist of `expect(...)` alone, or of `expect(...)`
/// followed only by `not`, `resolves`, `rejects` or Chai's connecting words.
pub(crate) struct ExpectWithoutMatcher(RuleInfo);

impl ExpectWithoutMatcher {
    pub(crate) fn new() -> Self {
        Self(info(
            "expect-without-matcher",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an `expect(...)` chain ends without a matcher, so it asserts nothing",
        ))
    }
}

impl Default for ExpectWithoutMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExpectWithoutMatcher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const CONNECTORS: &[&str] = &[
            "not", "resolves", "rejects", "to", "be", "been", "is", "that", "which", "and", "has", "have",
            "with", "at", "of", "same", "but", "does", "still", "also", "deep", "nested", "own", "ordered",
            "any", "all", "itself", "should",
        ];
        for found in testing::expects(cx) {
            if found.matcher_call.is_some() || !crate::syntax::discarded(found.end) {
                continue;
            }
            if found.chain.iter().all(|c| CONNECTORS.contains(c)) {
                cx.report(found.end, "this `expect` has no matcher and checks nothing").emit();
            }
        }
    }
}
