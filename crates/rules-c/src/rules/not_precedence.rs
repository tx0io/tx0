use tx0_c::kind::{
    AMP2, BANG, BINARY_EXPR, EQ2, FALSE_KW, GT, GT_EQ, INT_LITERAL, LITERAL, LT, LT_EQ, NEQ, PIPE2,
    PREFIX_EXPR, TRUE_KW,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{int_literal, one_line, operation, unparen};
use crate::types::{Base, type_of};

/// `!x == y`: `!` binds tighter than `==`, so this compares `!x`, which is 0 or 1, with
/// `y`. Usually `!(x == y)`, that is `x != y`, was meant.
///
/// Left alone are comparisons whose other side is a truth value too, or may be: `!a == !b`,
/// `!x == 0`, `!x == true`, a comparison, a logical operation, a variable declared `bool`,
/// and anything whose type the file does not show. So is `!!x`, which makes a truth value of
/// `x` on purpose. Some code compares `!x` with an integer flag on purpose, which is why the
/// rule is not in the default set.
pub(crate) struct NotPrecedence(RuleInfo);

impl NotPrecedence {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-precedence",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a negation with `!` is compared with a value that is not a truth value",
        ))
    }
}

impl Default for NotPrecedence {
    fn default() -> Self {
        Self::new()
    }
}

const COMPARISONS: [tx0_syntax::SyntaxKind; 6] = [EQ2, NEQ, LT, GT, LT_EQ, GT_EQ];

impl Rule for NotPrecedence {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let double = op.left.first_child().is_some_and(negation);
            if !COMPARISONS.contains(&op.op())
                || !negation(op.left)
                || double
                || truth_value(&scopes, op.right)
            {
                continue;
            }
            if !as_written(&scopes, expr) {
                continue;
            }
            let operator = String::from_utf8_lossy(op.operator.text()).into_owned();
            let negated = op.left.first_child().map(|n| one_line(cx, n)).unwrap_or_default();
            cx.report(expr, format!("`!{negated}` is compared with `{operator}`, not the comparison negated"))
                .note(format!("`!` binds tighter than `{operator}`; write `!(... {operator} ...)` if the comparison is to be negated"))
                .emit();
        }
    }
}

fn negation(expr: SyntaxNode<'_>) -> bool {
    expr.kind() == PREFIX_EXPR && expr.child_token(BANG).is_some()
}

/// Whether an expression is 0 or 1 by its form or its declared type, or may be.
fn truth_value<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>) -> bool {
    let expr = unparen(expr);
    if negation(expr) {
        return true;
    }
    if let Some(op) = operation(expr) {
        return COMPARISONS.contains(&op.op()) || op.op() == AMP2 || op.op() == PIPE2;
    }
    if expr.kind() == LITERAL {
        return expr.first_token().is_some_and(|t| {
            t.kind() == TRUE_KW
                || t.kind() == FALSE_KW
                || (t.kind() == INT_LITERAL && int_literal(t.text()).is_some_and(|(v, _, _)| v <= 1))
        });
    }
    type_of(scopes, expr).is_none_or(|t| t.derived.is_empty() && t.base == Base::Bool)
}
