use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{NOT_KW, TILDE, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::unparen;

/// `not not x`, `~~mask`: the two operators cancel out, except that `not not x` turns `x`
/// into a `bool`, which `bool(x)` says more plainly. A doubled operator is often a typo.
pub(crate) struct DoubleNegation(RuleInfo);

impl DoubleNegation {
    pub(crate) fn new() -> Self {
        Self(info(
            "double-negation",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`not` or `~` is applied twice in a row",
        ))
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
        for expr in cx.nodes_of(UNARY_EXPR) {
            let Some(op) =
                expr.first_token().map(tx0_syntax::SyntaxToken::kind).filter(|k| *k == NOT_KW || *k == TILDE)
            else {
                continue;
            };
            let Some(inner) = expr.first_child().map(unparen) else { continue };
            if inner.kind() != UNARY_EXPR
                || inner.first_token().map(tx0_syntax::SyntaxToken::kind) != Some(op)
            {
                continue;
            }
            // Only the outer of three or more is reported.
            if expr.parent().is_some_and(|p| {
                p.kind() == UNARY_EXPR && p.first_token().map(tx0_syntax::SyntaxToken::kind) == Some(op)
            }) {
                continue;
            }
            let message = if op == NOT_KW {
                "`not not` cancels out; `bool(...)` says the same more plainly"
            } else {
                "`~~` cancels out and leaves the value as it was"
            };
            cx.report(expr, message).emit();
        }
    }
}
