//! A comment that contains `<!--`. HTML comments do not nest: the first `-->` ends the
//! comment, and whatever follows it shows up on the page.

use tx0_diagnostics::Span;
use tx0_html::kind::COMMENT;
use tx0_rule::Context;

declare!(
    NestedComment,
    "nested-comment",
    Recommended,
    ["bug"],
    "a comment contains the start of another comment"
);

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let mut found = Vec::new();
    for i in 0..tree.tokens().len() {
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        for piece in token.leading_trivia() {
            if piece.kind() != COMMENT {
                continue;
            }
            let text = piece.text();
            if !text.starts_with(b"<!--") || text.starts_with(b"<!--[if") || text.len() < 8 {
                continue;
            }
            let inner = &text[4..text.len().saturating_sub(3)];
            if let Some(at) = inner.windows(4).position(|w| w == b"<!--") {
                let start = piece.text_range().start + 4 + u32::try_from(at).unwrap_or(0);
                found.push(start);
            }
        }
    }
    for start in found {
        cx.report_span(
            Span::new(start, start + 4),
            String::new(),
            "comments do not nest; the first `-->` ends this one",
        )
        .emit();
    }
}
