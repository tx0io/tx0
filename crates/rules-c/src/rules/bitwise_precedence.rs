use tx0_c::kind::{
    AMP, AMP2, BANG, BINARY_EXPR, CARET, EQ2, GT, GT_EQ, LT, LT_EQ, NAME_REF, NEQ, PAREN_EXPR, PIPE, PIPE2,
    PREFIX_EXPR, R_PAREN,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{Operation, one_line, operation};

/// `flags & MASK == 0`: comparisons bind tighter than `&`, `|` and `^`, so this is
/// `flags & (MASK == 0)`, a test of the lowest bit against the result of a comparison. The
/// bits were meant to be compared: `(flags & MASK) == 0`.
///
/// One operand must be a comparison written without parentheses and the other something
/// that is not already true or false, such as another comparison: `a == b & c == d`
/// combines two truth values without short-circuiting, which is done on purpose. Where `&`
/// follows a name in parentheses, as in `(ulong)&x`, the parentheses may be a cast to a type
/// declared in a header, and `&` the address operator.
pub(crate) struct BitwisePrecedence(RuleInfo);

impl BitwisePrecedence {
    pub(crate) fn new() -> Self {
        Self(info(
            "bitwise-precedence",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a comparison is an operand of a bitwise operator without parentheses",
        ))
    }
}

impl Default for BitwisePrecedence {
    fn default() -> Self {
        Self::new()
    }
}

const COMPARISONS: [tx0_syntax::SyntaxKind; 6] = [EQ2, NEQ, LT, GT, LT_EQ, GT_EQ];

impl Rule for BitwisePrecedence {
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
            if ![AMP, PIPE, CARET].contains(&op.op()) {
                continue;
            }
            let (comparison, other) = match (comparison(op.left), comparison(op.right)) {
                (true, false) => (op.left, op.right),
                (false, true) => (op.right, op.left),
                _ => continue,
            };
            if truth_value(other) || maybe_cast(op) || !as_written(&scopes, expr) {
                continue;
            }
            let operator = String::from_utf8_lossy(op.operator.text()).into_owned();
            let text = one_line(cx, comparison);
            cx.report(expr, format!("`{text}` is compared before `{operator}` is applied"))
                .note(format!(
                    "comparisons bind tighter than `{operator}`; put the bitwise operation in parentheses"
                ))
                .emit();
        }
    }
}

/// Whether `&` may be the address operator after a cast to a type the parser did not know:
/// `(ulong)&x` reads as `(ulong) & x` when `ulong` is declared in a header.
fn maybe_cast(op: Operation<'_>) -> bool {
    op.op() == AMP
        && op.operator.prev_token().is_some_and(|t| {
            t.kind() == R_PAREN
                && t.parent().kind() == PAREN_EXPR
                && t.parent().children().all(|c| c.kind() == NAME_REF)
        })
}

fn comparison(expr: SyntaxNode<'_>) -> bool {
    operation(expr).is_some_and(|o| COMPARISONS.contains(&o.op()))
}

/// Whether an expression is already a truth value: a comparison, a logical operation or a
/// negation.
fn truth_value(expr: SyntaxNode<'_>) -> bool {
    let expr = crate::syntax::unparen(expr);
    operation(expr).is_some_and(|o| COMPARISONS.contains(&o.op()) || o.op() == AMP2 || o.op() == PIPE2)
        || (expr.kind() == PREFIX_EXPR && expr.child_token(BANG).is_some())
}
