use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// `a && a`, `x < x`, `n - n` or `s == s`: an operator applied to the same operand twice gives
/// a fixed or redundant result, which usually means one side was meant to be something else.
///
/// Where floating-point numbers behave differently, the operand must be known not to be one: `x
/// != x` is the test for NaN, so `==`, `!=`, `<=`, `>=`, `-`, `/` and `%` are reported only for
/// variables whose declared type or literal initializer is not `Double` or `Float`. Operands
/// that call functions or create objects may give different values each time and are left
/// alone, as are operands without names.
pub(crate) struct IdenticalOperands(RuleInfo);

impl IdenticalOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-operands",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "both operands of an operator or comparison are the same",
        ))
    }
}

impl Default for IdenticalOperands {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            let any_type = matches!(op.kind(), AMP2 | PIPE2 | EQ3 | NEQ2 | LT | GT)
                || op.kind() == IDENT && matches!(token_text(op), "and" | "or" | "xor");
            let numeric = matches!(op.kind(), EQ2 | NEQ | LT_EQ | GT_EQ | MINUS | SLASH | PERCENT);
            if !any_type && !numeric {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let (left, right) = (unparen(left), unparen(right));
            if !same_tokens(left, right) || may_vary(left) || recovered(node) {
                continue;
            }
            if !left.descendants().chain(std::iter::once(left)).any(|n| n.kind() == NAME_REF) {
                continue;
            }
            if numeric && !not_floating(&scopes, left) {
                continue;
            }
            cx.report(node, format!("both operands of `{}` are `{}`", token_text(op), one_line(left))).emit();
        }
    }
}

/// Whether an operand is known not to be a floating-point number.
fn not_floating(scopes: &Scopes<'_>, operand: SyntaxNode<'_>) -> bool {
    if operand.kind() != NAME_REF {
        return false;
    }
    scopes.var_of(operand).and_then(|var| known_type(scopes, var)).is_some_and(|known| {
        !matches!(known.name.as_str(), "Double" | "Float" | "Number" | "Any" | "Comparable")
    })
}
