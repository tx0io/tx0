//! A page whose `html` element has no `lang`: screen readers pick a voice and
//! pronunciation by the language of the page, browsers offer translation by it, and
//! without it they guess.
//!
//! In Thymeleaf templates, a page that takes its `html` element from a layout with
//! `th:replace` or `layout:decorate`, and a file of fragments, are left alone.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    HtmlWithoutLang,
    "html-without-lang",
    Recommended,
    ["accessibility"],
    "a page does not declare its language"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    // A file of Thymeleaf fragments is never a page itself: its `html` element only wraps
    // the fragments that other pages take.
    let fragments =
        doc.elements.iter().any(|e| e.name != "html" && (e.has("th:fragment") || e.has("data-th-fragment")));
    for (_, html) in doc.named("html") {
        if fragments && !html.has("th:fragment") && !html.has("data-th-fragment") {
            continue;
        }
        if html.unknown("lang") || html.bound("lang") || html.bound("xml:lang") {
            continue;
        }
        at_tag(cx, &doc, html, "the `html` element has no `lang` attribute naming the language of the page");
    }
}
