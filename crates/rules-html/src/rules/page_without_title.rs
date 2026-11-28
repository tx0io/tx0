//! A whole page without a `title` element: the title names the browser tab, bookmarks and
//! search results, and it is the first thing a screen reader announces.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    PageWithoutTitle,
    "page-without-title",
    Recommended,
    ["accessibility"],
    "a page has no title element"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    if doc.elements.iter().any(|e| e.name == "title" && !e.foreign) {
        return;
    }
    if let Some((_, html)) = doc.named("html").next() {
        at_tag(cx, &doc, html, "the page has no `title` element");
    }
}
