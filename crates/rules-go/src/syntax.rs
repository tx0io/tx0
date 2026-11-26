//! Questions about Go syntax that several rules ask.

use tx0_go::kind::{ARROW, CALL_EXPR, PAREN_EXPR};
use tx0_syntax::{SyntaxKind, SyntaxNode};

/// Whether two nodes consist of the same tokens, ignoring whitespace and comments.
pub(crate) fn same_tokens(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    fn significant(n: SyntaxNode<'_>) -> impl Iterator<Item = (SyntaxKind, &[u8])> {
        n.tokens().filter(|t| !t.text().is_empty()).map(|t| (t.kind(), t.text()))
    }
    significant(a).eq(significant(b))
}

/// Whether evaluating the expression may have effects or give a different value each time,
/// which is the case as soon as it calls anything or receives from a channel.
pub(crate) fn may_vary(expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr)
        .chain(expr.descendants())
        .any(|n| n.kind() == CALL_EXPR || n.tokens().any(|t| t.kind() == ARROW))
}

/// The node without enclosing parentheses.
pub(crate) fn unparen(mut node: SyntaxNode<'_>) -> SyntaxNode<'_> {
    while node.kind() == PAREN_EXPR {
        match node.first_child() {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// The operator token of a binary expression.
pub(crate) fn operator(expr: SyntaxNode<'_>) -> Option<SyntaxKind> {
    expr.child_tokens().map(tx0_syntax::SyntaxToken::kind).next()
}
