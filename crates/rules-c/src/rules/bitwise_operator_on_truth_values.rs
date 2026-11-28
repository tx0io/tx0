use tx0_c::kind::{AMP, AMP2, BANG, BINARY_EXPR, EQ2, GT, GT_EQ, LT, LT_EQ, NEQ, PIPE, PIPE2, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `if (n > 0 & buf[n - 1] == '\n')`: the bitwise operator evaluates both sides, so the
/// right one runs even when the left one is false and guards it. With truth values the
/// result is the same, but the guard is lost.
pub(crate) struct BitwiseOperatorOnTruthValues(RuleInfo);

impl BitwiseOperatorOnTruthValues {
    pub(crate) fn new() -> Self {
        Self(info(
            "bitwise-operator-on-truth-values",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "`&` or `|` combines two comparisons or negations, where `&&` or `||` was likely meant",
        ))
    }
}

impl Default for BitwiseOperatorOnTruthValues {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BitwiseOperatorOnTruthValues {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx
            .nodes_of(BINARY_EXPR)
            .filter(|e| operation(*e).is_some_and(|o| o.op() == AMP || o.op() == PIPE))
            .collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            if !truth_value(op.left) || !truth_value(op.right) || !super::as_written(&scopes, expr) {
                continue;
            }
            // Both sides without effects give the same result either way.
            if !crate::syntax::may_vary(op.right) {
                continue;
            }
            let operator = String::from_utf8_lossy(op.operator.text()).into_owned();
            let logical = if op.op() == AMP { "&&" } else { "||" };
            cx.report(
                expr,
                format!("`{operator}` evaluates both truth values; `{logical}` was likely meant"),
            )
            .emit();
        }
    }
}

/// Whether an expression is a comparison, a negation or a logical operation.
fn truth_value(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == BINARY_EXPR => {
            operation(expr).is_some_and(|o| [EQ2, NEQ, LT, GT, LT_EQ, GT_EQ, AMP2, PIPE2].contains(&o.op()))
        }
        k if k == PREFIX_EXPR => expr.first_token().is_some_and(|t| t.kind() == BANG),
        _ => false,
    }
}
