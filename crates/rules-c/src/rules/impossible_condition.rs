use tx0_c::kind::{AMP2, BINARY_EXPR, EQ2, GT, GT_EQ, LT, LT_EQ, NEQ, PIPE2};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::{may_vary, operation, same_tokens, unparen};

/// `x < 0 && x > 10` is never true and `x > 5 || x < 10` always is: the two ranges do not
/// overlap, or together cover every value. Usually one comparison is the wrong way round or
/// `&&` and `||` are swapped.
///
/// Both operands of the `&&` or `||` must compare the same expression, without calls or
/// side effects, with integer constants written with literals.
pub(crate) struct ImpossibleCondition(RuleInfo);

impl ImpossibleCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-condition",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-570"],
            "two comparisons of the same value with constants make a condition that is always false or always true",
        ))
    }
}

impl Default for ImpossibleCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImpossibleCondition {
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
            let and = match op.op() {
                k if k == AMP2 => true,
                k if k == PIPE2 => false,
                _ => continue,
            };
            let (Some(a), Some(b)) = (bound(op.left), bound(op.right)) else { continue };
            if !same_tokens(a.0, b.0) || may_vary(a.0) {
                continue;
            }
            let (ra, rb) = if and {
                (range(a.1, a.2), range(b.1, b.2))
            } else {
                (range(negate(a.1), a.2), range(negate(b.1), b.2))
            };
            let (Some(ra), Some(rb)) = (ra, rb) else { continue };
            if ra.0.max(rb.0) <= ra.1.min(rb.1) || !as_written(&scopes, expr) {
                continue;
            }
            let message =
                if and { "this condition is always false" } else { "this condition is always true" };
            cx.report(expr, message)
                .note("the two comparisons exclude each other or cover every value; one is probably reversed")
                .emit();
        }
    }
}

/// A comparison of an expression with a constant, turned so that the expression is on
/// the left: the expression, the operator and the constant.
fn bound(node: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxKind, i128)> {
    let node = unparen(node);
    let op = operation(node).filter(|_| node.kind() == BINARY_EXPR)?;
    if ![LT, LT_EQ, GT, GT_EQ, EQ2, NEQ].contains(&op.op()) {
        return None;
    }
    if let Some(c) = constant(op.right) {
        return (constant(op.left).is_none()).then_some((unparen(op.left), op.op(), c));
    }
    let c = constant(op.left)?;
    let flipped = match op.op() {
        k if k == LT => GT,
        k if k == GT => LT,
        k if k == LT_EQ => GT_EQ,
        k if k == GT_EQ => LT_EQ,
        k => k,
    };
    Some((unparen(op.right), flipped, c))
}

/// The opposite comparison.
fn negate(op: SyntaxKind) -> SyntaxKind {
    match op {
        k if k == LT => GT_EQ,
        k if k == GT_EQ => LT,
        k if k == GT => LT_EQ,
        k if k == LT_EQ => GT,
        k if k == EQ2 => NEQ,
        _ => EQ2,
    }
}

/// The values for which `x op c` holds, as a closed range, if they form one.
fn range(op: SyntaxKind, c: i128) -> Option<(i128, i128)> {
    let (min, max) = (i128::MIN / 2, i128::MAX / 2);
    match op {
        k if k == LT => Some((min, c - 1)),
        k if k == LT_EQ => Some((min, c)),
        k if k == GT => Some((c + 1, max)),
        k if k == GT_EQ => Some((c, max)),
        k if k == EQ2 => Some((c, c)),
        _ => None,
    }
}
