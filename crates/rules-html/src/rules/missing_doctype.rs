//! A whole page that does not start with a doctype. Browsers render it in quirks mode,
//! which emulates bugs of old browsers in layout and CSS.

use tx0_html::kind::DOCTYPE;
use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    MissingDoctype,
    "missing-doctype",
    Recommended,
    ["bug"],
    "a page has no doctype and renders in quirks mode"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    let first = cx.tree().root().child_tokens().next().map(tx0_syntax::SyntaxToken::kind);
    let has = cx.tree().tokens().iter().take(8).any(|t| t.kind == DOCTYPE);
    if first != Some(DOCTYPE)
        && !has
        && let Some((_, html)) = doc.named("html").next()
    {
        at_tag(cx, &doc, html, "the page has no `<!DOCTYPE html>` and renders in quirks mode");
    }
}
