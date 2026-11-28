//! A whole page without `<meta name="description">`. Search engines show the description
//! under the title in results; without it they pick some text from the page.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    PageWithoutDescription,
    "page-without-description",
    Strict,
    ["seo"],
    "a page has no meta description"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    if !doc.whole || doc.templated {
        return;
    }
    let described = doc.named("meta").any(|(_, m)| m.lower("name").as_deref() == Some("description"));
    if !described && let Some((_, head)) = doc.named("head").next() {
        at_tag(cx, &doc, head, "the page has no `<meta name=\"description\">`");
    }
}
