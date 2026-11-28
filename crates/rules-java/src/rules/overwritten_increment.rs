use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, MINUS2, PLUS2, POSTFIX_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{one_line, operation, same_tokens, unparen};

/// `count = count++;` leaves `count` unchanged: the postfix increment yields the old value,
/// increments the variable, and then the assignment stores the old value back. `count++;`
/// or `count = count + 1;` was meant.
pub(crate) struct OverwrittenIncrement(RuleInfo);

impl OverwrittenIncrement {
    pub(crate) fn new() -> Self {
        Self(info(
            "overwritten-increment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a variable is assigned its own postfix increment or decrement, which leaves it unchanged",
        ))
    }
}

impl Default for OverwrittenIncrement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverwrittenIncrement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr).filter(|op| op.operator == "=") else { continue };
            let right = unparen(op.right);
            if right.kind() != POSTFIX_EXPR
                || !right.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
            {
                continue;
            }
            let Some(operand) = right.first_child() else { continue };
            if !same_tokens(unparen(operand), unparen(op.left)) {
                continue;
            }
            let text = one_line(cx, expr);
            cx.report(expr, format!("`{text}` stores the old value back, so nothing changes"))
                .note("the postfix operator yields the value before the update")
                .emit();
        }
    }
}
