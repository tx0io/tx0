use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `1 / 2` is 0: both operands are integers, so the division is an integer division even
/// when the result goes into a `Double`. `1.0 / 2` divides as floating point.
pub(crate) struct TruncatingLiteralDivision(RuleInfo);

impl TruncatingLiteralDivision {
    pub(crate) fn new() -> Self {
        Self(info(
            "integer-literal-division-truncates",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two integer literals are divided and the fraction is lost",
        ))
    }
}

impl Default for TruncatingLiteralDivision {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TruncatingLiteralDivision {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            if operator(node).is_none_or(|op| op.kind() != SLASH) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            if !is_literal(left, &[INT_LITERAL]) || !is_literal(right, &[INT_LITERAL]) {
                continue;
            }
            let (Some(a), Some(b)) = (int_value(left), int_value(right)) else { continue };
            if b == 0 || a % b == 0 {
                continue;
            }
            cx.report(node, format!("`{}` is an integer division and gives {}", one_line(node), a / b))
                .note("write one operand as a floating-point literal, such as `1.0`, to keep the fraction")
                .emit();
        }
    }
}
