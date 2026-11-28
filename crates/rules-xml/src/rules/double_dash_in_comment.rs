//! A comment that contains `--`. XML forbids it inside comments; parsers reject the
//! document. It usually comes from commenting out something that held a comment or a
//! command-line option.

use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_xml::kind::COMMENT;

declare!(
    DoubleDashInComment,
    "double-dash-in-comment",
    Default,
    ["bug"],
    "a comment contains two hyphens in a row"
);

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let mut found = Vec::new();
    for i in 0..tree.tokens().len() {
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        for piece in token.leading_trivia() {
            let text = piece.text();
            if piece.kind() != COMMENT || text.len() < 7 {
                continue;
            }
            let inner = &text[4..text.len() - 3];
            if let Some(at) = inner.windows(2).position(|w| w == b"--") {
                let start = piece.text_range().start + 4 + u32::try_from(at).unwrap_or(0);
                found.push(Span::new(start, start + 2));
            } else if inner.ends_with(b"-") {
                let start = piece.text_range().end - 4;
                found.push(Span::new(start, start + 1));
            }
        }
    }
    for span in found {
        cx.report_span(span, String::new(), "`--` is not allowed inside an XML comment").emit();
    }
}
