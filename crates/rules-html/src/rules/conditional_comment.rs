//! A conditional comment such as `<!--[if lt IE 9]>`. Only Internet Explorer up to
//! version 9 read them; to every current browser they are comments, and what is inside
//! never applies.

use tx0_diagnostics::Span;
use tx0_html::kind::COMMENT;
use tx0_rule::Context;

declare!(
    ConditionalComment,
    "conditional-comment",
    Strict,
    ["maintainability"],
    "a conditional comment targets Internet Explorer"
);

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let mut found = Vec::new();
    for i in 0..tree.tokens().len() {
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        for piece in token.leading_trivia() {
            let text = piece.text();
            if piece.kind() == COMMENT && (text.starts_with(b"<!--[if") || text.starts_with(b"<![if")) {
                let range = piece.text_range();
                let end = text
                    .iter()
                    .position(|&b| b == b']')
                    .map_or(range.end, |p| range.start + u32::try_from(p + 1).unwrap_or(0));
                found.push(Span::new(range.start, end));
            }
        }
    }
    for span in found {
        cx.report_span(span, String::new(), "conditional comments are read only by old Internet Explorer")
            .emit();
    }
}
