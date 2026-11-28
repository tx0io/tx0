use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::pytest::{expecting, is_assertion};

use super::info;

/// Inside `with pytest.raises(...)` or `with self.assertRaises(...)`, the statement that raises
/// ends the block; anything after it is skipped when the test passes. An assertion at the end
/// of such a block is never checked; it belongs after the `with` statement.
pub(crate) struct AssertionAfterRaisingCall(RuleInfo);

impl AssertionAfterRaisingCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertion-after-raising-call",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assertion is the last statement of a block that expects an exception, so it never runs",
        ))
    }
}

impl Default for AssertionAfterRaisingCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertionAfterRaisingCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for block in expecting(cx, &mut scopes) {
            if block.warning {
                continue;
            }
            let statements: Vec<_> = block.block.children().collect();
            if let [_, .., last] = statements.as_slice()
                && is_assertion(*last)
            {
                cx.report(
                    *last,
                    "this assertion comes after the statement expected to raise, so it never runs",
                )
                .emit();
            }
        }
    }
}
