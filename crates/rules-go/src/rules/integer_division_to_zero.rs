use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BINARY_EXPR, SLASH};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{int_value, operator};

/// `ratio := 1 / 2`: both operands are integer constants, so the division is an integer
/// division and the result is 0, even where it is later used as a float. One operand
/// written as a float, `1.0 / 2`, gives 0.5.
///
/// Reported is a division of two integer literals whose dividend is smaller than the
/// divisor and not 0.
pub(crate) struct IntegerDivisionToZero(RuleInfo);

impl IntegerDivisionToZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "integer-division-to-zero",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "two integer constants are divided, and the smaller by the larger gives 0",
        ))
    }
}

impl Default for IntegerDivisionToZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IntegerDivisionToZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            if operator(expr) != Some(SLASH) {
                continue;
            }
            let mut operands = expr.children();
            let (Some(a), Some(b)) = (operands.next(), operands.next()) else { continue };
            let (Some(x), Some(y)) = (int_value(a), int_value(b)) else { continue };
            if x != 0 && x < y {
                cx.report(expr, format!("`{}` is an integer division and gives 0", cx.text_of(expr)))
                    .note("write one operand as a float, such as `1.0`")
                    .emit();
            }
        }
    }
}
