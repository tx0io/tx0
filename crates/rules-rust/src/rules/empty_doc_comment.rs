use tx0_rule::Context;
use tx0_rust::kind::*;

declare! {
    /// A `///` with nothing after it renders as an empty paragraph and documents nothing.
    EmptyDocComment, "empty-doc-comment", Strict, Warning, ["maintainability"],
    "a documentation comment is empty"
}

impl EmptyDocComment {
    fn run(cx: &mut Context<'_>) {
        let tree = cx.tree();
        let mut found = Vec::new();
        for token in tree.root().tokens() {
            let pieces: Vec<_> = token.leading_trivia().filter(|p| p.kind() == DOC_COMMENT).collect();
            if pieces.is_empty() {
                continue;
            }
            let all_empty = pieces.iter().all(|p| {
                let t = String::from_utf8_lossy(p.text());
                t.trim_start_matches("///")
                    .trim_start_matches("//!")
                    .trim_start_matches("/**")
                    .trim_end_matches("*/")
                    .trim()
                    .is_empty()
            });
            if all_empty {
                found.push((token.text_range(), token));
            }
        }
        for (range, token) in found {
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(token.parent()),
                "the documentation comment is empty",
            )
            .emit();
        }
    }
}
