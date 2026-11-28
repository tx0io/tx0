use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::pytest::{expecting, is_assertion};

use super::info;

/// If any statement of a `with pytest.raises(...)` block raises the expected type, the test
/// passes, even when it is the setup on the first line rather than the call under test. The
/// block is best reduced to the one call that should raise, with setup before it.
pub(crate) struct SeveralCallsInRaisesBlock(RuleInfo);

impl SeveralCallsInRaisesBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "several-calls-in-raises-block",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a block that expects an exception or a warning holds several statements, so it is unclear which one is meant to raise",
        ))
    }
}

impl Default for SeveralCallsInRaisesBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeveralCallsInRaisesBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for block in expecting(cx, &mut scopes) {
            let statements: Vec<_> = block.block.children().filter(|s| !is_assertion(*s)).collect();
            let calling = statements
                .iter()
                .filter(|s| s.descendants().any(|n| n.kind() == tx0_python::kind::CALL_EXPR))
                .count();
            if calling > 1 {
                let what = if block.warning { "warn" } else { "raise" };
                cx.report(
                    block.call,
                    format!("{calling} statements in this block could {what}; keep only the call under test"),
                )
                .emit();
            }
        }
    }
}
