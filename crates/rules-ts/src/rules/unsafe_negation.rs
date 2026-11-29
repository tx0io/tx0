use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{BANG, BINARY_EXPR, PREFIX_EXPR};

use super::info;
use crate::syntax::{one_line, operation, recovered};

/// `!key in object` and `!value instanceof Type`: `!` binds tighter than `in` and
/// `instanceof`, so these negate the left operand and test whether `true` or `false` is a
/// key or an instance, which is never what is meant.
///
/// The fix to `!(key in object)` changes what the code does to what it says, and is
/// offered as unsafe.
pub(crate) struct UnsafeNegation(RuleInfo);

impl UnsafeNegation {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsafe-negation",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`!` negates the left operand of `in` or `instanceof` instead of the test",
        ))
    }
}

impl Default for UnsafeNegation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsafeNegation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            // `recovered` walks up to the statement, so it comes after the cheap tests.
            if (op.operator != "in" && op.operator != "instanceof") || recovered(expr) {
                continue;
            }
            let negated =
                op.left.kind() == PREFIX_EXPR && op.left.first_token().is_some_and(|t| t.kind() == BANG);
            let Some(operand) = op.left.first_child().filter(|_| negated) else { continue };
            let meant = format!("!({} {} {})", one_line(cx, operand), op.operator, one_line(cx, op.right));
            cx.report(
                expr,
                format!("`!` applies to `{}` only; did you mean `{meant}`?", one_line(cx, operand)),
            )
            .fix(
                Applicability::Unsafe,
                format!("negate the whole `{}` test", op.operator),
                vec![replace(expr, meant)],
            )
            .emit();
        }
    }
}
