use crate::syntax::calls_named;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Math.Round(2.5)` is 2 and `Math.Round(3.5)` is 4: by default .NET rounds halves to
/// even, which avoids bias in statistics but surprises in invoices and user-facing values.
/// Passing `MidpointRounding.AwayFromZero` or another mode states which rule applies.
pub(crate) struct MidpointRoundingDefault(RuleInfo);

impl MidpointRoundingDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "midpoint-rounding-default",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`Math.Round` rounds halves to the nearest even number, as no `MidpointRounding` is given",
        ))
    }
}

impl Default for MidpointRoundingDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MidpointRoundingDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Round"]) {
            if !call.receiver_is(&["Math", "System.Math", "decimal", "Decimal"]) {
                continue;
            }
            if !call.args.text().windows(8).any(|w| w == b"Midpoint") {
                cx.report(call.node, "`Math.Round` rounds halves to even here")
                    .note("pass a `MidpointRounding` mode")
                    .emit();
            }
        }
    }
}
