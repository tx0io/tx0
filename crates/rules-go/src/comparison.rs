//! Comparisons of an expression with constants, and the chains of `&&` and `||` that join
//! them, for rules that find chains whose result is fixed.

use tx0_go::kind::{
    AMP_AMP, BANG_EQ, BINARY_EXPR, EQ_EQ, GT, GT_EQ, LITERAL, LT, LT_EQ, MINUS, PIPE_PIPE, STRING, UNARY_EXPR,
};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use crate::scope::Scopes;
use crate::syntax::{int_value, may_vary, operator, same_tokens, unparen};

/// A constant operand.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Constant {
    Int(i128),
    Str(Vec<u8>),
}

/// `subject op constant`, with the constant on the right.
pub(crate) struct Comparison<'a> {
    pub(crate) subject: SyntaxNode<'a>,
    pub(crate) op: SyntaxKind,
    pub(crate) constant: Constant,
}

/// The value of an integer literal, a negated one or a constant string.
fn constant(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> Option<Constant> {
    let node = unparen(node);
    if node.kind() == UNARY_EXPR && node.child_token(MINUS).is_some() {
        let value = int_value(node.first_child()?)?;
        return Some(Constant::Int(-i128::from(value)));
    }
    if node.kind() == LITERAL && node.first_token().is_some_and(|t| t.kind() != STRING) {
        return int_value(node).map(|v| Constant::Int(i128::from(v)));
    }
    scopes.constant_string(node).map(Constant::Str)
}

/// The operator with its operands swapped: `<` for `>`.
fn flipped(op: SyntaxKind) -> SyntaxKind {
    match op {
        k if k == LT => GT,
        k if k == LT_EQ => GT_EQ,
        k if k == GT => LT,
        k if k == GT_EQ => LT_EQ,
        k => k,
    }
}

/// A comparison of an expression without effects with a constant.
pub(crate) fn comparison<'a>(scopes: &Scopes<'_>, expr: SyntaxNode<'a>) -> Option<Comparison<'a>> {
    let expr = unparen(expr);
    if expr.kind() != BINARY_EXPR {
        return None;
    }
    let op = operator(expr)?;
    if ![EQ_EQ, BANG_EQ, LT, LT_EQ, GT, GT_EQ].contains(&op) {
        return None;
    }
    let mut operands = expr.children();
    let (left, right) = (operands.next()?, operands.next()?);
    let (subject, op, constant) = match (constant(scopes, left), constant(scopes, right)) {
        (None, Some(c)) => (left, op, c),
        (Some(c), None) => (right, flipped(op), c),
        _ => return None,
    };
    let subject = unparen(subject);
    (!may_vary(subject)).then_some(Comparison { subject, op, constant })
}

/// The terms of a chain of one operator, `&&` or `||`, from the outermost expression
/// joined by it. Parenthesized chains of the same operator are taken apart too.
pub(crate) fn terms(expr: SyntaxNode<'_>, joiner: SyntaxKind) -> Vec<SyntaxNode<'_>> {
    let mut out = Vec::new();
    let mut stack = vec![expr];
    while let Some(node) = stack.pop() {
        let node = unparen(node);
        if node.kind() == BINARY_EXPR && operator(node) == Some(joiner) {
            let mut operands: Vec<_> = node.children().collect();
            operands.reverse();
            stack.extend(operands);
        } else {
            out.push(node);
        }
    }
    out
}

/// Whether an expression is the outermost of a chain of `joiner`, so that each chain is
/// looked at once.
pub(crate) fn chain_root(expr: SyntaxNode<'_>, joiner: SyntaxKind) -> bool {
    if expr.kind() != BINARY_EXPR || operator(expr) != Some(joiner) {
        return false;
    }
    let mut parent = expr.parent();
    while let Some(p) = parent.filter(|p| p.kind() == tx0_go::kind::PAREN_EXPR) {
        parent = p.parent();
    }
    !parent.is_some_and(|p| p.kind() == BINARY_EXPR && operator(p) == Some(joiner))
}

/// Pairs of comparisons in one chain that test the same subject.
pub(crate) fn pairs<'a>(
    scopes: &Scopes<'_>,
    expr: SyntaxNode<'a>,
    joiner: SyntaxKind,
) -> Vec<(Comparison<'a>, Comparison<'a>)> {
    debug_assert!(joiner == AMP_AMP || joiner == PIPE_PIPE);
    let comparisons: Vec<_> = terms(expr, joiner).into_iter().filter_map(|t| comparison(scopes, t)).collect();
    let mut out = Vec::new();
    let mut comparisons = comparisons.into_iter();
    let mut seen: Vec<Comparison<'a>> = Vec::new();
    for next in comparisons.by_ref() {
        if let Some(i) = seen.iter().position(|c| same_tokens(c.subject, next.subject)) {
            let first = seen.remove(i);
            out.push((first, next));
        } else {
            seen.push(next);
        }
    }
    out
}

/// Whether some value satisfies both comparisons. Integer constants are compared as real
/// numbers, since the subject may be a float: `x > 1 && x < 2` holds for 1.5. Strings are
/// compared only by equality.
pub(crate) fn satisfiable(a: &Comparison<'_>, b: &Comparison<'_>) -> Option<bool> {
    match (&a.constant, &b.constant) {
        (Constant::Int(x), Constant::Int(y)) => {
            let (low_a, high_a) = range(a.op, *x)?;
            let (low_b, high_b) = range(b.op, *y)?;
            let low = if low_a.0 == low_b.0 { (low_a.0, low_a.1 && low_b.1) } else { low_a.max(low_b) };
            let high =
                if high_a.0 == high_b.0 { (high_a.0, high_a.1 && high_b.1) } else { high_a.min(high_b) };
            Some(low.0 < high.0 || (low.0 == high.0 && low.1 && high.1))
        }
        (Constant::Str(x), Constant::Str(y)) if a.op == EQ_EQ && b.op == EQ_EQ => Some(x == y),
        _ => None,
    }
}

/// The lowest and highest values, each with whether it is included, that satisfy
/// `subject op value`, for the operators other than `!=`.
fn range(op: SyntaxKind, value: i128) -> Option<((i128, bool), (i128, bool))> {
    let (min, max) = ((i128::MIN, true), (i128::MAX, true));
    Some(match op {
        k if k == EQ_EQ => ((value, true), (value, true)),
        k if k == LT => (min, (value, false)),
        k if k == LT_EQ => (min, (value, true)),
        k if k == GT => ((value, false), max),
        k if k == GT_EQ => ((value, true), max),
        _ => return None,
    })
}
