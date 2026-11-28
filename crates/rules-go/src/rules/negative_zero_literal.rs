use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FLOAT, LITERAL, MINUS, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::unparen;

/// `x := -0.0`: Go's constants are exact numbers, and exact zero has no sign, so `-0.0`
/// is the same constant as `0.0` and the variable holds positive zero. Negative zero is
/// made at run time, as `math.Copysign(0, -1)`.
///
/// Reported is `-` applied to a floating-point literal whose digits are all zero.
pub(crate) struct NegativeZeroLiteral(RuleInfo);

impl NegativeZeroLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "negative-zero-literal",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`-0.0` is written for negative zero, but the constant is positive zero",
        ))
    }
}

impl Default for NegativeZeroLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegativeZeroLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[UNARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(UNARY_EXPR) {
            if expr.child_token(MINUS).is_none() {
                continue;
            }
            let Some(operand) = expr.first_child().map(unparen) else { continue };
            let Some(token) = operand.first_token().filter(|t| t.kind() == FLOAT) else { continue };
            if operand.kind() != LITERAL || !zero(token.text()) {
                continue;
            }
            cx.report(expr, "a constant zero has no sign, so this is positive zero")
                .note("negative zero is made at run time, as `math.Copysign(0, -1)`")
                .emit();
        }
    }
}

/// Whether a floating-point literal is zero: its mantissa has no digit but `0`.
fn zero(text: &[u8]) -> bool {
    let lower = text.to_ascii_lowercase();
    if lower.starts_with(b"0x") {
        let mantissa = lower[2..].split(|&b| b == b'p').next().unwrap_or_default();
        return mantissa.iter().all(|&b| b == b'0' || b == b'.' || b == b'_');
    }
    let mantissa = lower.split(|&b| b == b'e').next().unwrap_or_default();
    mantissa.iter().all(|&b| b == b'0' || b == b'.' || b == b'_')
}
