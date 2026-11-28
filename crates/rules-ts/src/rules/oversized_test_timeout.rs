use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{Constant, arguments, constant};

/// Timers in JavaScript hold at most 2147483647 milliseconds. Mocha treats a larger
/// `this.timeout(...)` as switching the timeout off, so the test can hang forever while
/// the code suggests a limit. `this.timeout(0)` says so plainly.
///
/// Reported are `this.timeout` and `jest.setTimeout` calls with a number above 2147483647.
pub(crate) struct OversizedTestTimeout(RuleInfo);

impl OversizedTestTimeout {
    pub(crate) fn new() -> Self {
        Self(info(
            "oversized-test-timeout",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a test timeout is set above the largest value timers accept, which Mocha takes to mean no timeout",
        ))
    }
}

impl Default for OversizedTestTimeout {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OversizedTestTimeout {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("imeout") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            if !matches!(target.text(), b"this.timeout" | b"jest.setTimeout" | b"vi.setConfig") {
                continue;
            }
            if let Some(Constant::Number(n)) = arguments(call).first().and_then(|a| constant(*a))
                && n > 2_147_483_647.0
            {
                cx.report(call, "this timeout is larger than timers allow, which turns it off").emit();
            }
        }
    }
}
