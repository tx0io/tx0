use tx0_c::kind::{BINARY_EXPR, CARET, GT2, LT2, MINUS, PIPE, PLUS, SLASH, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{literal_token, operation, unparen};

/// `size * 1`, `offset + 0` or `flags | 0`: the operation does nothing, which is either
/// left over from an edit or a sign that another constant was meant.
pub(crate) struct NeutralArithmetic(RuleInfo);

impl NeutralArithmetic {
    pub(crate) fn new() -> Self {
        Self(info(
            "neutral-arithmetic",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an operation with a literal leaves its other operand unchanged, as `x * 1` or `x + 0` do",
        ))
    }
}

impl Default for NeutralArithmetic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NeutralArithmetic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(BINARY_EXPR).collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            let k = op.op();
            let literal = |n: tx0_syntax::SyntaxNode<'_>| {
                let n = unparen(n);
                literal_token(n)
                    .filter(|t| t.kind() == tx0_c::kind::INT_LITERAL)
                    .and_then(|_| crate::facts::constant(n))
            };
            let (left, right) = (literal(op.left), literal(op.right));
            if left.is_some() && right.is_some() {
                continue;
            }
            let neutral = match right {
                Some(0) => [PLUS, MINUS, PIPE, CARET, LT2, GT2].contains(&k),
                Some(1) => k == STAR || k == SLASH,
                _ => false,
            } || match left {
                Some(0) => k == PLUS || k == PIPE || k == CARET,
                Some(1) => k == STAR,
                _ => false,
            };
            if !neutral || !super::as_written(&scopes, expr) {
                continue;
            }
            cx.report(expr, format!("`{}` leaves the value unchanged", crate::syntax::one_line(cx, expr)))
                .emit();
        }
    }
}
