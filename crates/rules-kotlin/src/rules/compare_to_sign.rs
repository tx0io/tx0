use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `a.compareTo(b) == 1` assumes that `compareTo` returns exactly 1 or -1. The contract of
/// `Comparable` only promises a negative number, zero or a positive number, and many
/// implementations return the difference of two values.
pub(crate) struct CompareToSign(RuleInfo);

impl CompareToSign {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-to-exact-value",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of `compareTo` is tested for equality with a value other than zero",
        ))
    }
}

impl Default for CompareToSign {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareToSign {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            if !matches!(op.kind(), EQ2 | NEQ) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let (call, value) = match (int_value(left), int_value(right)) {
                (_, Some(value)) => (left, value),
                (Some(value), None) => (right, value),
                (None, None) => continue,
            };
            if value == 0 {
                continue;
            }
            let Some(call) = Call::of(unparen(call)) else { continue };
            if call.name() != Some("compareTo") || call.arg_count() != 1 || call.receiver().is_none() {
                continue;
            }
            let sign = if value > 0 { "positive" } else { "negative" };
            cx.report(node, format!("`compareTo` may return any {sign} number, not only {value}"))
                .note(format!("compare with `{}` instead", if value > 0 { "> 0" } else { "< 0" }))
                .emit();
        }
    }
}
