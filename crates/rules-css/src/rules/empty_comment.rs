//! A comment with nothing in it, as `/* */`.

use tx0_css::kind::COMMENT;
use tx0_diagnostics::Span;
use tx0_rule::Context;

declare!(EmptyComment, "empty-comment", Strict, ["style"], "a comment is empty");

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let mut found = Vec::new();
    for i in 0..tree.tokens().len() {
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        for piece in token.leading_trivia() {
            let text = piece.text();
            if piece.kind() == COMMENT
                && text.len() >= 4
                && text[2..text.len() - 2].iter().all(u8::is_ascii_whitespace)
            {
                let range = piece.text_range();
                found.push(Span::new(range.start, range.end));
            }
        }
    }
    for span in found {
        cx.report_span(span, String::new(), "the comment is empty").emit();
    }
}
