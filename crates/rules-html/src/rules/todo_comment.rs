//! A comment that marks unfinished work with `TODO`, `FIXME` or `XXX`.

use tx0_diagnostics::Span;
use tx0_html::kind::COMMENT;
use tx0_rule::Context;

declare!(TodoComment, "todo-comment", Strict, ["maintainability"], "a comment marks unfinished work");

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let mut found = Vec::new();
    for i in 0..tree.tokens().len() {
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        for piece in token.leading_trivia() {
            if piece.kind() != COMMENT {
                continue;
            }
            let text = String::from_utf8_lossy(piece.text());
            let word = ["TODO", "FIXME", "XXX"].into_iter().find(|w| {
                text.match_indices(w).any(|(at, _)| {
                    let before = text[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
                    let after = text[at + w.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
                    before && after
                })
            });
            if let Some(word) = word {
                let range = piece.text_range();
                found.push((Span::new(range.start, range.end), word));
            }
        }
    }
    for (span, word) in found {
        cx.report_span(span, String::new(), format!("the comment marks unfinished work with {word}")).emit();
    }
}
