use tx0_rule::Context;
use tx0_rust::kind::{BLOCK_COMMENT, DOC_COMMENT, LINE_COMMENT};
use tx0_syntax::TokenId;

declare! {
    /// `TODO`, `FIXME`, `XXX` and `HACK` comments mark work that was put off. Listing them
    /// keeps them from being forgotten.
    TaskComment, "task-comment", Strict, Note, ["maintainability"],
    "a comment marks unfinished work"
}

const MARKERS: [&str; 4] = ["TODO", "FIXME", "XXX", "HACK"];

impl TaskComment {
    fn run(cx: &mut Context<'_>) {
        let tree = cx.tree();
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        let mut found = Vec::new();
        for i in 0..count {
            for piece in tree.token(TokenId(i)).leading_trivia() {
                if ![LINE_COMMENT, BLOCK_COMMENT, DOC_COMMENT].contains(&piece.kind()) {
                    continue;
                }
                let text = String::from_utf8_lossy(piece.text());
                let body = text.trim_start_matches(['/', '*', '!', ' ']);
                if let Some(marker) = MARKERS.iter().find(|m| {
                    body.starts_with(**m)
                        && body[m.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric())
                }) {
                    found.push((piece.text_range(), *marker));
                }
            }
        }
        for (range, marker) in found {
            let span = tx0_diagnostics::Span::new(range.start, range.end);
            let symbol = crate::symbol(tree.root());
            cx.report_span(span, symbol, format!("`{marker}` comment")).emit();
        }
    }
}
