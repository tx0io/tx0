use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `for (i in 0 until n)` compiles to a plain counting loop. `(0 until n).forEach { }`
/// allocates the range and iterates it through an iterator.
pub(crate) struct ForEachOnRange(RuleInfo);

impl ForEachOnRange {
    pub(crate) fn new() -> Self {
        Self(info(
            "for-each-over-range",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`(a..b).forEach { }` creates a range object where a `for` loop does not",
        ))
    }
}

impl Default for ForEachOnRange {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForEachOnRange {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("forEach") || call.lambdas().len() != 1 {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let receiver = unparen(receiver);
            let range = receiver.kind() == BINARY_EXPR
                && operator(receiver).is_some_and(|op| {
                    matches!(op.kind(), RANGE | RANGE_UNTIL) || matches!(token_text(op), "until" | "downTo")
                });
            if !range {
                continue;
            }
            cx.report(call.callee, "a `for` loop over the range avoids creating it").emit();
        }
    }
}
