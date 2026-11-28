//! An unquoted attribute value that holds a quote, `=`, `<` or a backquote, such as
//! `<a href=x"y>`. HTML reads it into the value, which is rarely what was meant.

use tx0_html::kind::{ATTR_VALUE, ATTRIBUTE};
use tx0_rule::Context;

declare!(
    QuoteInUnquotedValue,
    "quote-in-unquoted-value",
    Recommended,
    ["bug"],
    "an unquoted attribute value holds a quote or equals sign"
);

fn check(cx: &mut Context<'_>) {
    if crate::doc::Doc::of(cx).templated {
        return;
    }
    let attrs: Vec<_> = cx.nodes_of(ATTRIBUTE).collect();
    for attr in attrs {
        let Some(value) = attr.child_token(ATTR_VALUE) else { continue };
        let text = value.text();
        if matches!(text.first(), Some(b'"' | b'\''))
            || text.windows(2).any(|w| w == b"{{" || w == b"<%" || w == b"${")
        {
            continue;
        }
        if text.iter().any(|b| matches!(b, b'"' | b'\'' | b'=' | b'<' | b'`')) {
            cx.report(attr, "the unquoted value holds a quote, `=`, `<` or backquote; quote it").emit();
        }
    }
}
