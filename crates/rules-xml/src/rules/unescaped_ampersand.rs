//! A `&` that does not start an entity or character reference, as in `Tom & Jerry` or a
//! URL with `?a=1&b=2` in a value. XML requires `&amp;`; parsers reject the document.

use tx0_diagnostics::Span;
use tx0_rule::Context;
use tx0_xml::kind::{STRING, TEXT};

declare!(
    UnescapedAmpersand,
    "unescaped-ampersand",
    Default,
    ["bug"],
    "an ampersand does not start a reference"
);

/// The offsets of ampersands in text that do not start a reference.
pub(crate) fn bare(text: &[u8]) -> Vec<usize> {
    let mut found = Vec::new();
    for (i, _) in text.iter().enumerate().filter(|(_, b)| **b == b'&') {
        let rest = &text[i + 1..];
        let end = rest.iter().position(|&b| b == b';');
        let ok = end.is_some_and(|e| {
            let name = &rest[..e];
            !name.is_empty()
                && (name[0] == b'#' && name.len() > 1 && name[1..].iter().all(u8::is_ascii_alphanumeric)
                    || crate::doc::name_like(name))
        });
        if !ok {
            found.push(i);
        }
    }
    found
}

fn check(cx: &mut Context<'_>) {
    if super::templated(cx.text().as_bytes()) {
        return;
    }
    let tree = cx.tree();
    let mut spans = Vec::new();
    for (i, token) in tree.tokens().iter().enumerate() {
        if token.kind != TEXT && token.kind != STRING {
            continue;
        }
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        let base = token.text_range().start;
        for at in bare(token.text()) {
            let start = base + u32::try_from(at).unwrap_or(0);
            spans.push(Span::new(start, start + 1));
        }
    }
    for span in spans {
        cx.report_span(span, String::new(), "a bare `&` is not allowed in XML; write `&amp;`").emit();
    }
}
