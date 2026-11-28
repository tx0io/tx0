use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::calls;
use super::info;
use crate::syntax::string_constant;

/// `networkidle` waits until no request has been made for half a second. Pages that poll,
/// stream or load analytics never get there, and others get there at varying times, so
/// tests become slow and flaky. Waiting for the element or response the test needs is
/// reliable.
///
/// Reported are `waitForLoadState("networkidle")` and options with `waitUntil:
/// "networkidle"`.
pub(crate) struct QuietNetworkWait(RuleInfo);

impl QuietNetworkWait {
    pub(crate) fn new() -> Self {
        Self(info(
            "quiet-network-wait",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a Playwright test waits for the network to be idle, which is slow and unreliable",
        ))
    }
}

impl Default for QuietNetworkWait {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QuietNetworkWait {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("networkidle") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let args = calls::args(call);
            let state = crate::syntax::callee_name(call) == Some("waitForLoadState")
                && args.first().and_then(|a| string_constant(*a)).as_deref() == Some("networkidle");
            let option = args.iter().any(|a| {
                calls::property(*a, "waitUntil").and_then(string_constant).as_deref() == Some("networkidle")
            });
            if state || option {
                cx.report(call, "waiting for an idle network is slow and unreliable").emit();
            }
        }
    }
}
