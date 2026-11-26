//! Questions about Go syntax that several rules ask.

use tx0_go::kind::{ARROW, BLOCK, CALL_EXPR, NAME, PAREN_EXPR};
use tx0_rule::Context;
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

/// Like [`may_vary`], but with calls of `len` and `cap` counted as plain reads, which they
/// are unless the built-ins are shadowed.
pub(crate) fn may_vary_besides_len(expr: SyntaxNode<'_>) -> bool {
    let builtin = |f: SyntaxNode<'_>| f.kind() == NAME && (f.text() == b"len" || f.text() == b"cap");
    std::iter::once(expr).chain(expr.descendants()).any(|n| {
        n.child_token(ARROW).is_some() || (n.kind() == CALL_EXPR && !n.first_child().is_some_and(builtin))
    })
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

/// The parts of an `if` statement.
pub(crate) struct If<'a> {
    /// The statement before the condition, as in `if err := f(); err != nil`.
    pub(crate) init: Option<SyntaxNode<'a>>,
    pub(crate) condition: SyntaxNode<'a>,
    pub(crate) then: SyntaxNode<'a>,
    /// The `IF_STMT` or `BLOCK` after `else`.
    pub(crate) otherwise: Option<SyntaxNode<'a>>,
}

impl<'a> If<'a> {
    /// The parts of an `IF_STMT`, or `None` if it is incomplete.
    pub(crate) fn of(stmt: SyntaxNode<'a>) -> Option<Self> {
        let children: Vec<SyntaxNode<'a>> = stmt.children().collect();
        let at = children.iter().position(|n| n.kind() == BLOCK)?;
        let (init, condition) = match children[..at] {
            [condition] => (None, condition),
            [init, condition] => (Some(init), condition),
            _ => return None,
        };
        Some(Self { init, condition, then: children[at], otherwise: children.get(at + 1).copied() })
    }
}

/// The source text of a node on one line, for messages.
pub(crate) fn one_line(cx: &Context<'_>, node: SyntaxNode<'_>) -> String {
    cx.text_of(node).split_whitespace().collect::<Vec<_>>().join(" ")
}
