use crate::syntax::{Call, calls_named, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A hash code can be any `int`, `int.MinValue` included, and `Math.Abs(int.MinValue)` throws
/// `OverflowException` because the positive value does not fit. Masking the sign bit,
/// `hash & int.MaxValue`, or an unsigned remainder gives a non-negative value for every
/// input.
pub(crate) struct AbsOfHashCode(RuleInfo);

impl AbsOfHashCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "abs-of-hash-code",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`Math.Abs` is applied to a hash code, which throws for `int.MinValue`",
        ))
    }
}

impl Default for AbsOfHashCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AbsOfHashCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Abs"]) {
            if !call.receiver_is(&["Math", "System.Math"]) || call.arg_count() != 1 {
                continue;
            }
            let Some(arg) = call.arguments().next() else { continue };
            let Some(inner) = Call::of(unparen(arg)) else { continue };
            if inner.named("GetHashCode") || (inner.named("Combine") && inner.receiver_is(&["HashCode"])) {
                cx.report(call.node, "`Math.Abs` of a hash code throws when the hash is `int.MinValue`")
                    .note("mask the sign bit with `& int.MaxValue` instead")
                    .emit();
            }
        }
    }
}
