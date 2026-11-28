//! A page whose `html` element has no `lang`: screen readers pick a voice and
//! pronunciation by the language of the page, browsers offer translation by it, and
//! without it they guess.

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
    for (_, html) in doc.named("html") {
        if html.unknown("lang") || html.bound("lang") || html.bound("xml:lang") {
            continue;
        }
        at_tag(cx, &doc, html, "the `html` element has no `lang` attribute naming the language of the page");
    }
}
