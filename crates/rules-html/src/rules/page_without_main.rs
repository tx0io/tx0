//! A whole page without a `main` element or `role="main"`. Screen reader and keyboard
//! users jump to the main content by it, past headers and navigation.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(PageWithoutMain, "page-without-main", Strict, ["accessibility"], "a page has no main landmark");

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated || !doc.elements.iter().any(|e| e.name == "body") {
        return;
    }
    let has_main =
        doc.elements.iter().any(|e| e.name == "main" || e.lower("role").as_deref() == Some("main"));
    if !has_main && let Some((_, body)) = doc.named("body").next() {
        at_tag(cx, &doc, body, "the page has no `main` element");
    }
}
