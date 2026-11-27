//! The comments of a file, as the rules about comments read them.

use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree, TriviaClass};

/// A comment with where it is and the node of the token it precedes.
pub(super) struct Comment<'a> {
    pub(super) text: &'a str,
    pub(super) span: Span,
    pub(super) next: SyntaxNode<'a>,
}

/// The spans of the comments of a file with the node of the token after each, found once
/// for every rule that asks.
struct Spans(Vec<(u32, u32, NodeId)>);

impl Spans {
    fn new(tree: &SyntaxTree) -> Self {
        let text = tree.text();
        let mut out = Vec::new();
        for piece in tree.trivia() {
            if !matches!(piece.class, TriviaClass::Comment | TriviaClass::Directive) {
                continue;
            }
            let start = piece.start as usize;
            let rest = text.get(start..).unwrap_or_default();
            let len = if rest.starts_with(b"/*") {
                rest.windows(2).position(|w| w == b"*/").map_or(rest.len(), |i| i + 2)
            } else {
                rest.iter().position(|b| *b == b'\n' || *b == b'\r').unwrap_or(rest.len())
            };
            let end = u32::try_from(start + len).unwrap_or(u32::MAX);
            out.push((piece.start, end, tree.token_at_offset(end).parent().id()));
        }
        Self(out)
    }
}

/// Every comment of the file, in text order, including directives such as
/// `/// <reference>`.
pub(super) fn all<'a>(cx: &Context<'a>) -> Vec<Comment<'a>> {
    let spans = cx.shared(Spans::new);
    let tree = cx.tree();
    let text = cx.text();
    spans
        .0
        .iter()
        .map(|&(start, end, next)| Comment {
            text: text.get(start as usize..end as usize).unwrap_or(""),
            span: Span::new(start, end),
            next: tree.node(next),
        })
        .collect()
}

/// The text of a comment without its markers and surrounding space.
pub(super) fn body(comment: &str) -> &str {
    comment
        .strip_prefix("//")
        .or_else(|| comment.strip_prefix("/*").map(|c| c.strip_suffix("*/").unwrap_or(c)))
        .unwrap_or(comment)
        .trim()
}
