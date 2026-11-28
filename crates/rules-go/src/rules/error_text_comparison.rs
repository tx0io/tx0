use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, method_call, operator, unparen};

/// `if err.Error() == "record not found"`: the text of an error is meant for people, and
/// libraries change it, add context to it or wrap the error, after which the comparison
/// quietly stops matching. `errors.Is` with a sentinel error, or `errors.As` with an error
/// type, compares what the error is.
///
/// Reported are comparisons with `==` or `!=` between a call of a method `Error` without
/// arguments and a constant string.
pub(crate) struct ErrorTextComparison(RuleInfo);

impl ErrorTextComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-text-comparison",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an error is identified by comparing its message with a constant string",
        ))
    }
}

impl Default for ErrorTextComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorTextComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !matches!(operator(expr), Some(op) if op == EQ_EQ || op == BANG_EQ) {
                continue;
            }
            let operands: Vec<_> = expr.children().map(unparen).collect();
            let [left, right] = operands.as_slice() else { continue };
            let message = |n: tx0_syntax::SyntaxNode<'_>| {
                matches!(method_call(n), Some((_, b"Error"))) && arguments(n).is_empty()
            };
            let found = (message(*left) && scopes.constant_string(*right).is_some())
                || (message(*right) && scopes.constant_string(*left).is_some());
            if !found {
                continue;
            }
            cx.report(
                expr,
                "an error is identified by its message, which breaks when the message changes or is wrapped",
            )
            .note("compare with `errors.Is` or `errors.As` instead")
            .emit();
        }
    }
}
