//! The comments of a file, as the rules about comments read them.

use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_syntax::{SyntaxNode, TriviaClass};

/// A comment with where it is and the node of the token it precedes.
pub(super) struct Comment<'a> {
    pub(super) text: &'a str,
    pub(super) span: Span,
    pub(super) next: SyntaxNode<'a>,
}

/// Every comment of the file, in text order, including directives such as
/// `/// <reference>`.
pub(super) fn all<'a>(cx: &Context<'a>) -> Vec<Comment<'a>> {
    let tree = cx.tree();
    let text = cx.text();
    let mut out = Vec::new();
    for token in tree.root().tokens() {
        for piece in token
            .leading_trivia()
            .filter(|p| matches!(p.class(), TriviaClass::Comment | TriviaClass::Directive))
        {
            let range = piece.text_range();
            let body = text.get(range.start as usize..range.end as usize).unwrap_or("");
            out.push(Comment { text: body, span: Span::new(range.start, range.end), next: token.parent() });
        }
    }
    out
}

/// The text of a comment without its markers and surrounding space.
pub(super) fn body(comment: &str) -> &str {
    comment
        .strip_prefix("//")
        .or_else(|| comment.strip_prefix("/*").map(|c| c.strip_suffix("*/").unwrap_or(c)))
        .unwrap_or(comment)
        .trim()
}
