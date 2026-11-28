use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{BANG, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::syntax::unparen;

/// `!!ok`: negating a boolean twice gives it back unchanged. In Go this is never needed
/// to turn a value into a boolean, so a double `!` is a leftover of an edit or a typo for
/// a single one.
///
/// The fix keeps the operand, which keeps what the code does, so it is safe.
pub(crate) struct DoubleNegation(RuleInfo);

impl DoubleNegation {
    pub(crate) fn new() -> Self {
        Self(info("double-negation", Tier::Default, Level::Warning, &["bug"], "a boolean is negated twice"))
    }
}

impl Default for DoubleNegation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleNegation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[UNARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for outer in cx.nodes_of(UNARY_EXPR) {
            if outer.child_token(BANG).is_none() {
                continue;
            }
            let Some(inner) = outer.first_child().map(unparen) else { continue };
            if inner.kind() != UNARY_EXPR || inner.child_token(BANG).is_none() {
                continue;
            }
            // `!!!x` is reported once, at its outermost pair.
            if outer.parent().is_some_and(|p| p.kind() == UNARY_EXPR && p.child_token(BANG).is_some()) {
                continue;
            }
            let Some(operand) = inner.first_child() else { continue };
            let kept = cx.text_of(operand).to_owned();
            cx.report(outer, "`!!` negates the value twice and gives it back unchanged")
                .fix(Applicability::Safe, "remove both negations", vec![replace(outer, kept)])
                .emit();
        }
    }
}
