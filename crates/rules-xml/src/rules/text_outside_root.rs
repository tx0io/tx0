//! Text before or after the root element. Only comments, processing instructions and
//! whitespace may stand there; parsers reject the document.

use tx0_rule::Context;
use tx0_xml::kind::{DOCUMENT, TEXT};

declare!(
    TextOutsideRoot,
    "text-outside-root",
    Default,
    ["bug"],
    "a document has text outside its root element"
);

fn check(cx: &mut Context<'_>) {
    if super::templated(cx.text().as_bytes()) {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(DOCUMENT)
        .flat_map(|d| d.child_tokens().filter(|t| t.kind() == TEXT).collect::<Vec<_>>())
        .collect();
    for token in found {
        let range = token.text_range();
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            String::new(),
            "text outside the root element makes the document invalid",
        )
        .emit();
    }
}
