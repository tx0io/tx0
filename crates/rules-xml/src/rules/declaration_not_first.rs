//! An XML declaration, `<?xml ...?>`, that is not at the very start of the file. Parsers
//! reject it anywhere else, also after whitespace or a comment.

use tx0_rule::Context;
use tx0_xml::kind::PI;

declare!(
    DeclarationNotFirst,
    "declaration-not-first",
    Default,
    ["bug"],
    "the XML declaration is not at the start of the file"
);

fn check(cx: &mut Context<'_>) {
    if super::templated(cx.text().as_bytes()) {
        return;
    }
    let tree = cx.tree();
    let mut found = Vec::new();
    for (i, token) in tree.tokens().iter().enumerate() {
        if token.kind != PI {
            continue;
        }
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        let text = token.text();
        let declaration =
            text.len() > 6 && text[2..5].eq_ignore_ascii_case(b"xml") && text[5].is_ascii_whitespace();
        let start = token.text_range().start;
        if declaration && start != 0 && !(start == 3 && cx.text().starts_with('\u{feff}')) {
            found.push(token.text_range());
        }
    }
    for range in found {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.start + 5),
            String::new(),
            "the XML declaration must be the first thing in the file",
        )
        .emit();
    }
}
