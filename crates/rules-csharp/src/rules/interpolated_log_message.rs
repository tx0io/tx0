use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{INTERPOLATED_STRING, INTERPOLATION};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::calls_named;

/// `logger.LogInformation($"Order {id}")` formats the string even when the level is off, and
/// gives structured logging a different message for every value instead of one template with
/// named values. `logger.LogInformation("Order {Id}", id)` does neither.
pub(crate) struct InterpolatedLogMessage(RuleInfo);

impl InterpolatedLogMessage {
    pub(crate) fn new() -> Self {
        Self(info(
            "interpolated-log-message",
            Tier::Strict,
            Level::Warning,
            &["performance", "smell"],
            "a log message is built with string interpolation instead of a template",
        ))
    }
}

impl Default for InterpolatedLogMessage {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InterpolatedLogMessage {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const METHODS: [&str; 6] =
            ["LogTrace", "LogDebug", "LogInformation", "LogWarning", "LogError", "LogCritical"];
        for call in calls_named(cx, &METHODS) {
            if call.receiver.is_none() {
                continue;
            }
            if let Some(arg) = call.arguments().find(|a| {
                a.kind() == INTERPOLATED_STRING && a.descendants().any(|n| n.kind() == INTERPOLATION)
            }) {
                cx.report(arg, "this log message is interpolated instead of a template with arguments")
                    .emit();
            }
        }
    }
}
