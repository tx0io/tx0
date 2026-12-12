//! The sequence `]]>` in text outside a CDATA section. XML forbids it there, since it ends
//! CDATA sections; parsers reject the document.

use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_xml::kind::TEXT;

declare!(
    CdataEndInText,
    "cdata-end-in-text",
    Default,
    ["bug"],
    "text holds the end marker of a CDATA section"
);

fn check(cx: &mut Context<'_>) {
    if super::templated(cx.text().as_bytes()) {
        return;
    }
    let tree = cx.tree();
    let mut found = Vec::new();
    for (i, token) in tree.tokens().iter().enumerate() {
        if token.kind != TEXT {
            continue;
        }
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        if let Some(at) = token.text().windows(3).position(|w| w == b"]]>") {
            let start = token.text_range().start + u32::try_from(at).unwrap_or(0);
            found.push(Span::new(start, start + 3));
        }
    }
    for span in found {
        cx.report_span(span, String::new(), "`]]>` is not allowed in text; write `]]&gt;`").emit();
    }
}
