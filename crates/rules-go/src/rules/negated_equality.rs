use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{BANG, BANG_EQ, BINARY_EXPR, EQ_EQ, PAREN_EXPR, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::syntax::operator;

/// `!(a == b)` says `a != b` in a roundabout way, and `!(a != b)` says `a == b`. The
/// direct form is shorter and reads without the double turn.
///
/// The operand of `!` must be a parenthesized `==` or `!=` comparison. Only those two are
/// rewritten: `!(a < b)` differs from `a >= b` for floating-point NaN. The fix writes the
/// opposite operator and is safe.
pub(crate) struct NegatedEquality(RuleInfo);

impl NegatedEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-equality",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an equality test is negated with `!` instead of using the opposite operator",
        ))
    }
}

impl Default for NegatedEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[UNARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for not in cx.nodes_of(UNARY_EXPR) {
            if not.child_token(BANG).is_none() {
                continue;
            }
            let Some(paren) = not.first_child().filter(|p| p.kind() == PAREN_EXPR) else { continue };
            let Some(compare) = paren.first_child().filter(|c| c.kind() == BINARY_EXPR) else { continue };
            let opposite = match operator(compare) {
                Some(k) if k == EQ_EQ => "!=",
                Some(k) if k == BANG_EQ => "==",
                _ => continue,
            };
            let mut operands = compare.children();
            let (Some(left), Some(right)) = (operands.next(), operands.next()) else { continue };
            let rewritten = format!("{} {opposite} {}", cx.text_of(left), cx.text_of(right));
            cx.report(not, format!("this can be written as `{rewritten}`"))
                .fix(Applicability::Safe, format!("use `{opposite}`"), vec![replace(not, rewritten.as_str())])
                .emit();
        }
    }
}
