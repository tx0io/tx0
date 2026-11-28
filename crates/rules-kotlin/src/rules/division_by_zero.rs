use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `x / 0` and `x % 0` throw `ArithmeticException` when `x` is an integer, and give infinity
/// or `NaN` when it is a floating-point number. Either way the result is rarely what the
/// code meant.
pub(crate) struct DivisionByZero(RuleInfo);

impl DivisionByZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "division-by-literal-zero",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-369"],
            "a value is divided by the integer literal `0`",
        ))
    }
}

impl Default for DivisionByZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DivisionByZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR).chain(cx.nodes_of(ASSIGNMENT)) {
            let Some(op) = operator(node) else { continue };
            if !matches!(op.kind(), SLASH | PERCENT | SLASH_EQ | PERCENT_EQ) {
                continue;
            }
            let Some((_, right)) = operands(node) else { continue };
            if int_value(right) != Some(0) {
                continue;
            }
            cx.report(
                node,
                "dividing by the integer `0` throws for integers and gives infinity or NaN for floats",
            )
            .emit();
        }
    }
}
