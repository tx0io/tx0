use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::BINARY_EXPR;

use super::info;
use crate::syntax::{Constant, constant, operation};

/// Most decimal fractions have no exact binary representation, so the result of a
/// computation is often a tiny bit off: `0.1 + 0.2 === 0.3` is false. Comparing with a
/// tolerance, or in integers such as cents, is reliable.
///
/// Reported are `===`, `!==`, `==` and `!=` comparisons where one side is a number literal
/// with a fractional part.
pub(crate) struct FloatEquality(RuleInfo);

impl FloatEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-equality",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a number is compared for equality with a literal that has a fraction, which floating point arithmetic rarely hits exactly",
        ))
    }
}

impl Default for FloatEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| matches!(o.operator, "===" | "!==" | "==" | "!="))
            else {
                continue;
            };
            let fractional = |n: tx0_syntax::SyntaxNode<'_>| {
                n.kind() == tx0_ts::kind::LITERAL
                    && n.first_token()
                        .is_some_and(|t| t.kind() == tx0_ts::kind::NUMBER && t.text().contains(&b'.'))
                    && matches!(constant(n), Some(Constant::Number(v)) if v.fract() != 0.0 && v.is_finite())
            };
            let computed = |n: tx0_syntax::SyntaxNode<'_>| {
                let n = crate::syntax::unparen(n);
                n.kind() != tx0_ts::kind::LITERAL
                    && n.kind() != tx0_ts::kind::PREFIX_EXPR
                    && n.kind() != tx0_ts::kind::TEMPLATE_EXPR
            };
            if (fractional(op.left) && computed(op.right)) || (fractional(op.right) && computed(op.left)) {
                cx.report(expr, "this compares a floating point value for exact equality with a fraction")
                    .emit();
            }
        }
    }
}
