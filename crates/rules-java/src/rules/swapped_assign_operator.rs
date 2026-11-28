use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ASSIGN_EXPR, BANG, EQ, MINUS, PLUS, PREFIX_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{one_line, operation};

/// `x =+ 1`: an assignment whose sign is written against the `=` and apart from its
/// operand reads like `x += 1`, but assigns `+1`. The same holds for `=-` and `-=`, and
/// for `=!`, which assigns a negation where `!=` was meant.
///
/// Only that spacing is reported: `x = -1` and `x =-1` say what they do.
pub(crate) struct SwappedAssignOperator(RuleInfo);

impl SwappedAssignOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "swapped-assign-operator",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`=+`, `=-` or `=!` is written where `+=`, `-=` or `!=` was likely meant",
        ))
    }
}

impl Default for SwappedAssignOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwappedAssignOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr).filter(|op| op.operator == "=") else { continue };
            let value = op.right;
            if value.kind() != PREFIX_EXPR {
                continue;
            }
            let Some(sign) = value.first_token() else { continue };
            let (written, meant) = match sign.kind() {
                k if k == PLUS => ("+", "+="),
                k if k == MINUS => ("-", "-="),
                k if k == BANG => ("!", "!="),
                _ => continue,
            };
            let attached = sign
                .prev_token()
                .is_some_and(|eq| eq.kind() == EQ && eq.text_range().end == sign.text_range().start);
            let apart = sign.next_token().is_some_and(|t| t.text_range().start > sign.text_range().end);
            let Some(operand) = value.first_child().filter(|_| attached && apart) else { continue };
            let operand = one_line(cx, operand);
            cx.report(
                value,
                format!("`={written}` assigns `{written}{operand}`; `{meant}` may have been meant"),
            )
            .emit();
        }
    }
}
