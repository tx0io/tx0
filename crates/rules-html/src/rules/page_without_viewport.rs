//! A whole page without a viewport meta element. Phones then lay it out at desktop width
//! and shrink it, so text is tiny until the reader zooms.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    PageWithoutViewport,
    "page-without-viewport",
    Strict,
    ["seo"],
    "a page has no viewport meta element"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    let has = doc.named("meta").any(|(_, m)| m.lower("name").as_deref() == Some("viewport"));
    if !has && let Some((_, head)) = doc.named("head").next() {
        at_tag(
            cx,
            &doc,
            head,
            "the page has no `<meta name=\"viewport\">` and renders at desktop width on phones",
        );
    }
}
