use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;

/// `CONNECTION_PRIORITY_HIGH` shortens the connection interval for throughput, at the cost
/// of power for as long as the connection lasts. Balanced or low power suits most
/// devices.
///
/// Reported is `requestConnectionPriority` with `CONNECTION_PRIORITY_HIGH`.
pub(crate) struct HighPriorityBluetooth(RuleInfo);

impl HighPriorityBluetooth {
    pub(crate) fn new() -> Self {
        Self(info(
            "high-priority-bluetooth",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a Bluetooth connection is switched to high priority, which keeps the radio busy and drains the battery",
        ))
    }
}

impl Default for HighPriorityBluetooth {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HighPriorityBluetooth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["requestConnectionPriority"]) {
            if call.arguments().next().is_some_and(|a| a.text().ends_with(b"CONNECTION_PRIORITY_HIGH")) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "high connection priority keeps the radio busy").emit();
        }
    }
}
