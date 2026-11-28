use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{BANG, BINARY_EXPR, PREFIX_EXPR};

use super::info;
use crate::syntax::{one_line, operation, recovered};

/// `!status === "done"`: `!` binds tighter than `===`, so this compares the boolean
/// `!status` with a string, which is never equal. `status !== "done"` was meant.
///
/// Reported are `==`, `===`, `!=` and `!==` whose left operand is a single `!` applied to
/// something, and whose right operand is not a boolean literal, a comparison or another
/// negation, with which comparing a negated value can make sense. The fix to `!(a === b)`
/// changes what the code does, so it is unsafe.
pub(crate) struct NegatedEqualityOperand(RuleInfo);

impl NegatedEqualityOperand {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-equality-operand",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`!a === b` negates the left operand instead of the comparison",
        ))
    }
}

impl Default for NegatedEqualityOperand {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedEqualityOperand {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| matches!(o.operator, "==" | "===" | "!=" | "!=="))
            else {
                continue;
            };
            let negated =
                op.left.kind() == PREFIX_EXPR && op.left.first_token().is_some_and(|t| t.kind() == BANG);
            let Some(operand) = op.left.first_child().filter(|_| negated) else { continue };
            if operand.kind() == PREFIX_EXPR && operand.first_token().is_some_and(|t| t.kind() == BANG) {
                continue;
            }
            let right = crate::syntax::unparen(op.right);
            let boolean_right =
                matches!(crate::syntax::constant(right), Some(crate::syntax::Constant::Bool(_)))
                    || (right.kind() == PREFIX_EXPR && right.first_token().is_some_and(|t| t.kind() == BANG))
                    || operation(right).is_some();
            if boolean_right || recovered(expr) {
                continue;
            }
            let meant = format!("!({} {} {})", one_line(cx, operand), op.operator, one_line(cx, op.right));
            cx.report(
                expr,
                format!("`!` applies to `{}` only; did you mean `{meant}`?", one_line(cx, operand)),
            )
            .fix(Applicability::Unsafe, "negate the whole comparison", vec![replace(expr, meant)])
            .emit();
        }
    }
}
