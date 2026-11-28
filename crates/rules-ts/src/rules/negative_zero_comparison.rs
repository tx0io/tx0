use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, LITERAL, MINUS, NUMBER, PREFIX_EXPR};

use super::info;
use crate::syntax::{number_value, one_line, operation, recovered, unparen};

/// `x === -0`: comparisons do not tell `-0` from `+0`, so this is also true when `x` is
/// `0`. `Object.is(x, -0)` is the test for negative zero.
///
/// Every comparison operator is checked, since `x < -0` and `x < 0` mean the same too.
pub(crate) struct NegativeZeroComparison(RuleInfo);

impl NegativeZeroComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "negative-zero-comparison",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is compared with `-0`, which comparisons do not tell from `0`",
        ))
    }
}

impl Default for NegativeZeroComparison {
    fn default() -> Self {
        Self::new()
    }
}

const COMPARISONS: [&str; 8] = ["===", "!==", "==", "!=", "<", "<=", ">", ">="];

impl Rule for NegativeZeroComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !COMPARISONS.contains(&op.operator) || recovered(expr) {
                continue;
            }
            let Some(zero) = [op.right, op.left].into_iter().find(|n| negative_zero(*n)) else { continue };
            let message = format!("`{}` treats `-0` and `0` alike", one_line(cx, expr));
            cx.report(expr, message)
                .label(zero, "negative zero")
                .note("`Object.is(x, -0)` tells them apart")
                .emit();
        }
    }
}

/// Whether an expression is a negated zero literal, such as `-0` or `-0.0`.
fn negative_zero(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() != PREFIX_EXPR || expr.first_token().is_none_or(|t| t.kind() != MINUS) {
        return false;
    }
    let operand = expr.first_child().map(unparen);
    operand.is_some_and(|o| {
        o.kind() == LITERAL
            && o.first_token().is_some_and(|t| t.kind() == NUMBER && number_value(t.text()) == Some(0.0))
    })
}
