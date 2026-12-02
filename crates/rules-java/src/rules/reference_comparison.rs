//! What the rules on comparing strings and boxed numbers by reference share.

use std::rc::Rc;

use tx0_java::kind::{BINARY_EXPR, BLOCK, METHOD_CALL, SWITCH_GROUP};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode};

use crate::scope::Scopes;
use crate::syntax::{Call, asserted, is_body, operation, recovered, same_tokens, unparen};
use crate::types::{Type, type_of};

/// The `==` and `!=` comparisons of a file, in text order, with the types of their operands,
/// worked out once for the rules that compare by type.
pub(crate) struct Equalities(pub(crate) Vec<Equality>);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Equality {
    pub(crate) expr: NodeId,
    /// The types of the operands as written.
    pub(crate) left: Option<Type>,
    pub(crate) right: Option<Type>,
    /// The types of the operands without parentheses.
    pub(crate) bare_left: Option<Type>,
    pub(crate) bare_right: Option<Type>,
}

pub(crate) fn equalities(cx: &Context<'_>) -> Rc<Equalities> {
    cx.shared(|_| {
        let scopes = Scopes::of(cx);
        let typed = |written: SyntaxNode<'_>| {
            let ty = type_of(&scopes, written);
            let bare = unparen(written);
            (ty, if bare == written { ty } else { type_of(&scopes, bare) })
        };
        let found = cx
            .nodes_of(BINARY_EXPR)
            .filter_map(|expr| {
                let op = operation(expr)?;
                if op.operator != "==" && op.operator != "!=" {
                    return None;
                }
                let ((left, bare_left), (right, bare_right)) = (typed(op.left), typed(op.right));
                Some(Equality { expr: expr.id(), left, right, bare_left, bare_right })
            })
            .collect();
        Equalities(found)
    })
}

/// The `==` and `!=` comparisons of a file whose operands both have a type for which
/// `wanted` holds, with their operator, left out when they are a shortcut before a call of
/// `equals` on the same operands or among the arguments of an assertion.
pub(crate) fn comparisons<'a>(
    cx: &Context<'a>,
    wanted: impl Fn(Type) -> bool,
) -> Vec<(SyntaxNode<'a>, &'a str, SyntaxNode<'a>, SyntaxNode<'a>)> {
    let mut out = Vec::new();
    let tree = cx.tree();
    for equality in &equalities(cx).0 {
        if !equality.bare_left.is_some_and(&wanted) || !equality.bare_right.is_some_and(&wanted) {
            continue;
        }
        let expr = tree.node(equality.expr);
        let Some(op) = operation(expr) else { continue };
        let (left, right) = (unparen(op.left), unparen(op.right));
        if recovered(expr) || asserted(expr) {
            continue;
        }
        if compared_with_equals(expr, left, right) {
            continue;
        }
        out.push((expr, op.operator, left, right));
    }
    out
}

/// Whether the statement with a comparison, or one after it in its block, also compares
/// one of its operands with `equals`, so that the comparison of references is a shortcut,
/// as in `a == b || a.equals(b)` or `if (a == b) return true; ... return a.equals(b);`.
pub(crate) fn compared_with_equals(
    expr: SyntaxNode<'_>,
    left: SyntaxNode<'_>,
    right: SyntaxNode<'_>,
) -> bool {
    let statement = std::iter::once(expr)
        .chain(expr.ancestors())
        .take_while(|a| !is_body(*a))
        .find(|a| a.parent().is_some_and(|p| p.kind() == BLOCK || p.kind() == SWITCH_GROUP));
    let Some(statement) = statement else { return false };
    let following = std::iter::successors(Some(statement), |s| s.next_sibling());
    following.flat_map(SyntaxNode::descendants).filter(|n| n.kind() == METHOD_CALL).filter_map(Call::of).any(
        |call| {
            let name = call.name.text();
            if !name.starts_with(b"equals") && name != b"compare" && name != b"compareTo" {
                return false;
            }
            let mut parts = call.receiver.into_iter().chain(call.arguments()).map(unparen);
            parts.any(|p| same_tokens(p, left) || same_tokens(p, right))
        },
    )
}
