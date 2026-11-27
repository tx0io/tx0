//! What the rules on comparing strings and boxed numbers by reference share.

use tx0_java::kind::{BINARY_EXPR, BLOCK, METHOD_CALL, SWITCH_GROUP};
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::{Call, asserted, is_body, operation, recovered, same_tokens, unparen};
use crate::types::{Type, type_of};

/// The `==` and `!=` comparisons of a file whose operands both have a type for which
/// `wanted` holds, with their operator, left out when they are a shortcut before a call of
/// `equals` on the same operands or among the arguments of an assertion.
pub(crate) fn comparisons<'a>(
    scopes: &Scopes<'_>,
    root: SyntaxNode<'a>,
    wanted: impl Fn(Type) -> bool,
) -> Vec<(SyntaxNode<'a>, &'a str, SyntaxNode<'a>, SyntaxNode<'a>)> {
    let mut out = Vec::new();
    for expr in root.descendants().filter(|n| n.kind() == BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if op.operator != "==" && op.operator != "!=" {
            continue;
        }
        let (left, right) = (unparen(op.left), unparen(op.right));
        let typed = |e| type_of(scopes, e).is_some_and(&wanted);
        if !typed(left) || !typed(right) || recovered(expr) || asserted(expr) {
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
fn compared_with_equals(expr: SyntaxNode<'_>, left: SyntaxNode<'_>, right: SyntaxNode<'_>) -> bool {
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
