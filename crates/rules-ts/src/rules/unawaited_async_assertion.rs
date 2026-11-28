use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};

/// `expect(promise).resolves.toBe(x)` returns a promise that settles when the check is
/// done. If the test does not await or return it, the test ends first and passes, and a
/// failed check surfaces later or never.
///
/// Reported are statements that consist of an `expect` chain with `resolves` or `rejects`
/// ending in a matcher call, without `await` or `return`.
pub(crate) struct UnawaitedAsyncAssertion(RuleInfo);

impl UnawaitedAsyncAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "unawaited-async-assertion",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assertion on a promise with `resolves` or `rejects` is neither awaited nor returned",
        ))
    }
}

impl Default for UnawaitedAsyncAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnawaitedAsyncAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            if found.matcher_call.is_none()
                || !found.chain.iter().any(|c| *c == "resolves" || *c == "rejects")
            {
                continue;
            }
            if crate::syntax::discarded(found.end) {
                cx.report(
                    found.end,
                    "this assertion on a promise is not awaited, so the test ends before it",
                )
                .emit();
            }
        }
    }
}
