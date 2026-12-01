use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BANG, MINUS, PREFIX_EXPR, TILDE};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, replace};

use super::info;
use crate::syntax::snippet;

/// `!!done` is `done` and `~~mask` is `mask`: the doubled operator undoes itself. It is
/// usually a typing slip, or a leftover from another language where `!!` converts to bool.
pub(crate) struct DoubledUnary(RuleInfo);

impl DoubledUnary {
    pub(crate) fn new() -> Self {
        Self(info(
            "doubled-unary",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a unary operator is applied twice in a row, as in `!!x` or `- -x`",
        ))
    }
}

impl Default for DoubledUnary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubledUnary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(PREFIX_EXPR) {
            let Some(op) = expr.child_tokens().next() else { continue };
            if !(op.kind() == BANG || op.kind() == TILDE || op.kind() == MINUS) {
                continue;
            }
            let Some(inner) = expr.first_child() else { continue };
            if inner.kind() != PREFIX_EXPR
                || inner.child_tokens().next().is_none_or(|t| t.kind() != op.kind())
            {
                continue;
            }
            if expr.parent().is_some_and(|p| {
                p.kind() == PREFIX_EXPR && p.child_tokens().next().is_some_and(|t| t.kind() == op.kind())
            }) {
                continue;
            }
            let shown = snippet(expr);
            let operand = inner.first_child().map(|o| String::from_utf8_lossy(o.text()).into_owned());
            let mut report =
                cx.report(expr, format!("`{shown}` applies the same operator twice, which undoes itself"));
            if let Some(operand) = operand {
                report =
                    report.fix(Applicability::Safe, "remove both operators", vec![replace(expr, operand)]);
            }
            report.emit();
        }
    }
}
