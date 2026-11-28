use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;

/// `isMounted` was used to avoid setting state after unmounting. It is not available on
/// class components defined with ES classes and hides the real problem, a subscription or
/// request that is not cancelled in `componentWillUnmount`.
///
/// Reported are calls of `this.isMounted()`.
pub(crate) struct IsMountedCall(RuleInfo);

impl IsMountedCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "is-mounted-call",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a class component asks `this.isMounted()`, which React has removed",
        ))
    }
}

impl Default for IsMountedCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IsMountedCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("isMounted") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if crate::syntax::callee(call).is_some_and(|c| c.text() == b"this.isMounted") {
                cx.report(
                    call,
                    "`isMounted` is not available on class components; cancel the work on unmount instead",
                )
                .emit();
            }
        }
    }
}
